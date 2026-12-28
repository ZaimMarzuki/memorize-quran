//! Offscreen-FBO video rendering inside an egui paint callback.
//!
//! libmpv always renders to the whole target framebuffer with its own
//! viewport, so each frame goes to an app-owned RGBA8 framebuffer sized to the
//! video rect and is then blitted onto the window's default framebuffer.

use std::sync::Arc;

use eframe::egui;
use eframe::egui_glow;
use eframe::glow::{self, HasContext};

use crate::i18n::{Strings, fill1};
use crate::mpv::{GetProcAddress, Mpv, MpvError, RenderContext};

/// A video render failure surfaced to the UI as a toast, in the active UI
/// language via [`RenderError::message`].
#[derive(Debug, Clone)]
pub enum RenderError {
    /// The offscreen framebuffer/texture target could not be created.
    Target(String),
    /// libmpv failed to render a frame.
    Frame(MpvError),
}

impl RenderError {
    /// Localized detail message (wrapped by the toast template).
    pub fn message(&self, strings: &Strings) -> String {
        match self {
            RenderError::Target(detail) => fill1(strings.render_target_failed, detail),
            RenderError::Frame(err) => err.message(strings),
        }
    }
}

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
    error: ErrorSlot,
    /// egui context, kept so the first error can request a repaint and reach
    /// the UI as a toast.
    ctx: Option<egui::Context>,
}

/// First render error of a failing streak.
///
/// The first error is logged and handed to the UI once; further failing
/// frames are ignored until a frame renders successfully again.
#[derive(Default)]
struct ErrorSlot {
    current: Option<RenderError>,
    delivered: bool,
}

impl ErrorSlot {
    /// Record a failing frame. Returns `true` only for the first error of the
    /// streak, so callers can log it once.
    fn record(&mut self, error: RenderError) -> bool {
        if self.current.is_some() {
            return false;
        }
        self.current = Some(error);
        self.delivered = false;
        true
    }

    /// A frame rendered successfully: clear the streak.
    fn clear(&mut self) {
        self.current = None;
        self.delivered = false;
    }

    /// The first error of the current streak, at most once, for the UI.
    fn take_new(&mut self) -> Option<RenderError> {
        if self.current.is_some() && !self.delivered {
            self.delivered = true;
            self.current.clone()
        } else {
            None
        }
    }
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
            error: ErrorSlot::default(),
            ctx: None,
        })
    }

    /// First render error since the last successful frame, once per failing
    /// streak, for the UI to show. `None` when rendering is fine or the
    /// error was already handed out.
    pub fn take_new_error(&mut self) -> Option<RenderError> {
        self.error.take_new()
    }

    /// Ask egui to repaint whenever mpv has a new frame.
    pub fn set_repaint(&mut self, ctx: &egui::Context) {
        self.ctx = Some(ctx.clone());
        if let Some(rc) = &self.rc {
            let ctx = ctx.clone();
            rc.set_update_callback(Box::new(move || ctx.request_repaint()));
        }
    }

    /// Record a render error for the current failing streak; logs the first
    /// one and asks for a repaint so the UI can surface it as a toast.
    fn record_error(&mut self, error: RenderError) {
        if self.error.record(error) {
            let first = self
                .error
                .current
                .as_ref()
                .expect("just recorded")
                .message(crate::i18n::default_language().strings);
            eprintln!("{first}");
            if let Some(ctx) = &self.ctx {
                ctx.request_repaint();
            }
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
                    self.record_error(RenderError::Target(err));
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
            Ok(()) => self.error.clear(),
            Err(err) => self.record_error(RenderError::Frame(err)),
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

#[cfg(test)]
mod tests {
    use super::{ErrorSlot, RenderError};
    use crate::i18n;
    use crate::mpv::MpvError;

    fn id_strings() -> &'static i18n::Strings {
        i18n::default_language().strings
    }

    fn en_strings() -> &'static i18n::Strings {
        i18n::language("en").unwrap().strings
    }

    #[test]
    fn error_slot_logs_and_delivers_first_error_once() {
        let mut slot = ErrorSlot::default();
        assert!(slot.take_new().is_none());

        assert!(slot.record(RenderError::Target("pertama".into())));
        // Further failing frames of the same streak are ignored.
        assert!(!slot.record(RenderError::Target("kedua".into())));
        let first = slot.take_new().expect("first error delivered");
        assert_eq!(
            first.message(id_strings()),
            "gagal membuat target render video: pertama"
        );
        // Delivered once; the streak continuing does not re-deliver it.
        assert!(slot.take_new().is_none());
        assert!(!slot.record(RenderError::Target("ketiga".into())));
        assert!(slot.take_new().is_none());
    }

    #[test]
    fn error_slot_rearms_after_success() {
        let mut slot = ErrorSlot::default();
        assert!(slot.record(RenderError::Target("pertama".into())));
        assert_eq!(
            slot.take_new().map(|e| e.message(id_strings())),
            Some("gagal membuat target render video: pertama".into())
        );

        slot.clear();
        assert!(slot.take_new().is_none());

        assert!(slot.record(RenderError::Target("lagi".into())));
        assert_eq!(
            slot.take_new().map(|e| e.message(id_strings())),
            Some("gagal membuat target render video: lagi".into())
        );
    }

    #[test]
    fn render_error_messages_follow_the_ui_language() {
        let target = RenderError::Target("no GL".into());
        assert!(
            target
                .message(id_strings())
                .contains("gagal membuat target render")
        );
        let en = target.message(en_strings());
        assert!(
            en.contains("failed to create the video render target") && en.contains("no GL"),
            "{en}"
        );
        assert!(!en.contains("gagal"), "{en}");

        let frame = RenderError::Frame(MpvError::Mpv {
            code: -1,
            msg: "boom".into(),
        });
        assert!(frame.message(id_strings()).contains("Kesalahan mpv (-1)"));
        let en = frame.message(en_strings());
        assert!(en.contains("mpv error (-1)") && en.contains("boom"), "{en}");
    }
}
