//! Offscreen-FBO video rendering inside an egui paint callback.
//!
//! libmpv always renders to the whole target framebuffer with its own
//! viewport, so each frame goes to an app-owned RGBA8 framebuffer sized to the
//! video rect and is then blitted onto the window's default framebuffer.

use std::sync::Arc;

use eframe::egui;
use eframe::egui_glow;
use eframe::glow::{self, HasContext};

use crate::mpv::{GetProcAddress, Mpv, MpvError, RenderContext};

struct Target {
    fbo: glow::Framebuffer,
    tex: glow::Texture,
    w: i32,
    h: i32,
}

pub struct VideoRender {
    /// Keeps the mpv core alive for as long as the render context exists.
    _mpv: Arc<Mpv>,
    rc: Option<RenderContext>,
    target: Option<Target>,
    pending_error: Option<MpvError>,
}

// The render context is only touched on the UI thread through the `Mutex`
// shared with egui's paint callback. That sharing requires `Send`, even
// though the value never actually moves to another thread.
unsafe impl Send for VideoRender {}

impl VideoRender {
    /// Create the mpv OpenGL render context (an OpenGL context must be current).
    pub fn new(mpv: Arc<Mpv>, get_proc: GetProcAddress) -> Result<Self, MpvError> {
        let rc = mpv.create_render_context(get_proc)?;
        Ok(Self {
            _mpv: mpv,
            rc: Some(rc),
            target: None,
            pending_error: None,
        })
    }

    /// Ask egui to repaint whenever mpv has a new frame.
    pub fn set_repaint(&self, ctx: &egui::Context) {
        if let Some(rc) = &self.rc {
            let ctx = ctx.clone();
            rc.set_update_callback(Box::new(move || ctx.request_repaint()));
        }
    }

    /// Render the current mpv frame into the callback's rect.
    pub fn paint(&mut self, info: egui::PaintCallbackInfo, painter: &egui_glow::Painter) {
        let gl: &glow::Context = painter.gl();
        let vp = info.viewport_in_pixels();
        let (w, h) = (vp.width_px, vp.height_px);
        if w <= 0 || h <= 0 || self.rc.is_none() {
            return;
        }

        unsafe {
            gl.disable(glow::SCISSOR_TEST);
        }

        if self.target.as_ref().is_none_or(|t| t.w != w || t.h != h) {
            self.destroy_target(gl);
            match unsafe { create_target(gl, w, h) } {
                Ok(target) => self.target = Some(target),
                Err(err) => {
                    eprintln!("gagal membuat target render video: {err}");
                    // Keep the disable/enable pairing intact for egui's scissoring.
                    unsafe {
                        gl.enable(glow::SCISSOR_TEST);
                    }
                    return;
                }
            }
        }
        let fbo = self.target.as_ref().expect("target just created").fbo;

        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
        }
        let render_result = match self.rc.as_ref() {
            Some(rc) => {
                // FLIP_Y: mpv's FBO output puts the image top at row 0, so
                // without the flip the blit below shows the video upside-down.
                let result = rc.render(fbo.0.get() as i32, w, h, true);
                rc.report_swap();
                result
            }
            None => Ok(()),
        };
        match render_result {
            Ok(()) => self.pending_error = None,
            Err(err) => {
                if self.pending_error.is_none() {
                    eprintln!("gagal merender frame video: {err}");
                }
                self.pending_error = Some(err);
            }
        }

        unsafe {
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(fbo));
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, None);
            gl.blit_framebuffer(
                0,
                0,
                w,
                h,
                vp.left_px,
                vp.from_bottom_px,
                vp.left_px + w,
                vp.from_bottom_px + h,
                glow::COLOR_BUFFER_BIT,
                glow::LINEAR,
            );
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.enable(glow::SCISSOR_TEST);
        }
    }

    /// Release the mpv render context and (when `gl` is available) the GL
    /// target. Idempotent.
    pub fn free(&mut self, gl: Option<&glow::Context>) {
        if let Some(rc) = self.rc.take() {
            rc.free();
        }
        match gl {
            Some(gl) => self.destroy_target(gl),
            None => self.target = None,
        }
    }

    fn destroy_target(&mut self, gl: &glow::Context) {
        if let Some(target) = self.target.take() {
            unsafe {
                gl.delete_framebuffer(target.fbo);
                gl.delete_texture(target.tex);
            }
        }
    }
}

/// Create an RGBA8 framebuffer + texture of `w` x `h` pixels, cleared to black.
///
/// # Safety
/// `gl` must be the current OpenGL context.
unsafe fn create_target(gl: &glow::Context, w: i32, h: i32) -> Result<Target, String> {
    let tex = unsafe { gl.create_texture() }?;
    let fbo = match unsafe { gl.create_framebuffer() } {
        Ok(fbo) => fbo,
        Err(err) => {
            unsafe { gl.delete_texture(tex) };
            return Err(err);
        }
    };
    unsafe {
        gl.bind_texture(glow::TEXTURE_2D, Some(tex));
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::RGBA8 as i32,
            w,
            h,
            0,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::Slice(None),
        );
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_MIN_FILTER,
            glow::LINEAR as i32,
        );
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_MAG_FILTER,
            glow::LINEAR as i32,
        );
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_WRAP_S,
            glow::CLAMP_TO_EDGE as i32,
        );
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_WRAP_T,
            glow::CLAMP_TO_EDGE as i32,
        );
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
        gl.framebuffer_texture_2d(
            glow::FRAMEBUFFER,
            glow::COLOR_ATTACHMENT0,
            glow::TEXTURE_2D,
            Some(tex),
            0,
        );
        gl.clear_color(0.0, 0.0, 0.0, 1.0);
        gl.clear(glow::COLOR_BUFFER_BIT);
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        gl.bind_texture(glow::TEXTURE_2D, None);
    }
    Ok(Target { fbo, tex, w, h })
}
