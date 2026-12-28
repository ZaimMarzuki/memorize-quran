//! Runtime FFI binding to libmpv via `libloading`.
//!
//! Struct layouts, enum values, and function signatures follow the headers in
//! `third_party/mpv-dev/include/mpv/` (`client.h`, `render.h`, `render_gl.h`).
//! Only the client API functions needed by the player are bound.

use std::cell::Cell;
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::fmt;
use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use libloading::Library;

use crate::i18n::{Strings, fill1, fill2, fill3};

const DLL_NAME: &str = "libmpv-2.dll";

// enum mpv_format (client.h)
const MPV_FORMAT_STRING: c_int = 1;
const MPV_FORMAT_FLAG: c_int = 3;
const MPV_FORMAT_DOUBLE: c_int = 5;

// enum mpv_event_id (client.h)
const MPV_EVENT_NONE: c_int = 0;
const MPV_EVENT_SHUTDOWN: c_int = 1;
const MPV_EVENT_END_FILE: c_int = 7;
const MPV_EVENT_FILE_LOADED: c_int = 8;
const MPV_EVENT_PROPERTY_CHANGE: c_int = 22;

// enum mpv_render_param_type (render.h)
const MPV_RENDER_PARAM_INVALID: c_int = 0;
const MPV_RENDER_PARAM_API_TYPE: c_int = 1;
const MPV_RENDER_PARAM_OPENGL_INIT_PARAMS: c_int = 2;
const MPV_RENDER_PARAM_OPENGL_FBO: c_int = 3;
const MPV_RENDER_PARAM_FLIP_Y: c_int = 4;

/// Options applied by `Mpv::new` before `mpv_initialize`.
const DEFAULT_OPTIONS: [(&str, &str); 11] = [
    ("vo", "libmpv"),
    ("hwdec", "auto-safe"),
    ("keep-open", "yes"),
    ("osc", "no"),
    ("input-default-bindings", "no"),
    ("input-vo-keyboard", "no"),
    ("osd-level", "0"),
    ("terminal", "no"),
    ("idle", "yes"),
    ("hr-seek", "yes"),
    // The volume slider goes up to 150; mpv's default maximum is 130.
    ("volume-max", "150"),
];

/// Opaque `mpv_handle` (client.h).
#[repr(C)]
struct MpvHandle {
    _private: [u8; 0],
}

/// Opaque `mpv_render_context` (render.h).
#[repr(C)]
struct MpvRenderContext {
    _private: [u8; 0],
}

/// `mpv_event` (client.h).
#[repr(C)]
#[allow(dead_code)] // fields exist for the C layout; `error` is unused here
struct RawEvent {
    event_id: c_int,
    error: c_int,
    reply_userdata: u64,
    data: *mut c_void,
}

/// `mpv_event_property` (client.h).
#[repr(C)]
#[allow(dead_code)] // fields exist for the C layout
struct RawEventProperty {
    name: *const c_char,
    format: c_int,
    data: *mut c_void,
}

/// `mpv_event_end_file` (client.h).
#[repr(C)]
#[allow(dead_code)] // only `reason` and `error` are read; the rest keeps the C layout
struct RawEventEndFile {
    reason: c_int,
    error: c_int,
    playlist_entry_id: i64,
    playlist_insert_id: i64,
    playlist_insert_num_entries: c_int,
}

/// `mpv_render_param` (render.h).
#[repr(C)]
#[allow(dead_code)] // fields exist for the C layout
struct RawRenderParam {
    type_: c_int,
    data: *mut c_void,
}

/// `mpv_opengl_init_params` (render_gl.h).
#[repr(C)]
#[allow(dead_code)] // fields exist for the C layout
struct RawOpenglInitParams {
    get_proc_address: Option<unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_void>,
    get_proc_address_ctx: *mut c_void,
}

/// `mpv_opengl_fbo` (render_gl.h).
#[repr(C)]
#[allow(dead_code)] // fields exist for the C layout
struct RawOpenglFbo {
    fbo: c_int,
    w: c_int,
    h: c_int,
    internal_format: c_int,
}

type FnCreate = unsafe extern "C" fn() -> *mut MpvHandle;
type FnInitialize = unsafe extern "C" fn(*mut MpvHandle) -> c_int;
type FnTerminateDestroy = unsafe extern "C" fn(*mut MpvHandle);
type FnSetOptionString =
    unsafe extern "C" fn(*mut MpvHandle, *const c_char, *const c_char) -> c_int;
type FnSetProperty =
    unsafe extern "C" fn(*mut MpvHandle, *const c_char, c_int, *mut c_void) -> c_int;
type FnSetPropertyString =
    unsafe extern "C" fn(*mut MpvHandle, *const c_char, *const c_char) -> c_int;
type FnGetProperty =
    unsafe extern "C" fn(*mut MpvHandle, *const c_char, c_int, *mut c_void) -> c_int;
type FnCommand = unsafe extern "C" fn(*mut MpvHandle, *const *const c_char) -> c_int;
type FnObserveProperty = unsafe extern "C" fn(*mut MpvHandle, u64, *const c_char, c_int) -> c_int;
type FnWaitEvent = unsafe extern "C" fn(*mut MpvHandle, f64) -> *mut RawEvent;
type FnErrorString = unsafe extern "C" fn(c_int) -> *const c_char;
type FnFree = unsafe extern "C" fn(*mut c_void);
type FnRenderContextCreate =
    unsafe extern "C" fn(*mut *mut MpvRenderContext, *mut MpvHandle, *mut RawRenderParam) -> c_int;
type UpdateFn = unsafe extern "C" fn(*mut c_void);
type FnRenderContextSetUpdateCallback =
    unsafe extern "C" fn(*mut MpvRenderContext, Option<UpdateFn>, *mut c_void);
type FnRenderContextRender =
    unsafe extern "C" fn(*mut MpvRenderContext, *mut RawRenderParam) -> c_int;
type FnRenderContextReportSwap = unsafe extern "C" fn(*mut MpvRenderContext);
type FnRenderContextFree = unsafe extern "C" fn(*mut MpvRenderContext);

/// Function pointers resolved from libmpv.
struct MpvApi {
    create: FnCreate,
    initialize: FnInitialize,
    terminate_destroy: FnTerminateDestroy,
    set_option_string: FnSetOptionString,
    set_property: FnSetProperty,
    set_property_string: FnSetPropertyString,
    get_property: FnGetProperty,
    command: FnCommand,
    observe_property: FnObserveProperty,
    wait_event: FnWaitEvent,
    error_string: FnErrorString,
    free: FnFree,
    render_context_create: FnRenderContextCreate,
    render_context_set_update_callback: FnRenderContextSetUpdateCallback,
    render_context_render: FnRenderContextRender,
    render_context_report_swap: FnRenderContextReportSwap,
    render_context_free: FnRenderContextFree,
}

/// A loaded libmpv library and its resolved function pointers.
pub struct Lib {
    _library: Library,
    api: MpvApi,
}

/// A required function symbol missing from a loaded libmpv library; the UI
/// formats it in the active UI language via [`MpvError::message`].
#[derive(Debug, Clone, PartialEq, Eq)]
struct SymbolLoadError {
    symbol: String,
    detail: String,
}

fn load_symbol<T: Copy>(library: &Library, name: &[u8]) -> Result<T, SymbolLoadError> {
    let symbol = String::from_utf8_lossy(&name[..name.len().saturating_sub(1)]).into_owned();
    let symbol = unsafe { library.get::<T>(name) }.map_err(|err| SymbolLoadError {
        symbol: symbol.clone(),
        detail: err.to_string(),
    })?;
    Ok(*symbol)
}

impl MpvApi {
    fn load(library: &Library) -> Result<Self, SymbolLoadError> {
        Ok(Self {
            create: load_symbol(library, b"mpv_create\0")?,
            initialize: load_symbol(library, b"mpv_initialize\0")?,
            terminate_destroy: load_symbol(library, b"mpv_terminate_destroy\0")?,
            set_option_string: load_symbol(library, b"mpv_set_option_string\0")?,
            set_property: load_symbol(library, b"mpv_set_property\0")?,
            set_property_string: load_symbol(library, b"mpv_set_property_string\0")?,
            get_property: load_symbol(library, b"mpv_get_property\0")?,
            command: load_symbol(library, b"mpv_command\0")?,
            observe_property: load_symbol(library, b"mpv_observe_property\0")?,
            wait_event: load_symbol(library, b"mpv_wait_event\0")?,
            error_string: load_symbol(library, b"mpv_error_string\0")?,
            free: load_symbol(library, b"mpv_free\0")?,
            render_context_create: load_symbol(library, b"mpv_render_context_create\0")?,
            render_context_set_update_callback: load_symbol(
                library,
                b"mpv_render_context_set_update_callback\0",
            )?,
            render_context_render: load_symbol(library, b"mpv_render_context_render\0")?,
            render_context_report_swap: load_symbol(library, b"mpv_render_context_report_swap\0")?,
            render_context_free: load_symbol(library, b"mpv_render_context_free\0")?,
        })
    }
}

impl Lib {
    /// Resolve `mpv_error_string` for `code`.
    fn error_string(&self, code: c_int) -> String {
        let ptr = unsafe { (self.api.error_string)(code) };
        unsafe { cstr_to_string(ptr) }
    }

    /// Build an `MpvError::Mpv` from a negative mpv error code.
    fn error(&self, code: c_int) -> MpvError {
        MpvError::Mpv {
            code,
            msg: self.error_string(code),
        }
    }
}

fn load_from_path(path: &Path) -> Result<Lib, MpvError> {
    let library = unsafe { Library::new(path) }
        .map_err(|err| MpvError::LoadFailed(format!("{}: {err}", path.display())))?;
    let api = MpvApi::load(&library).map_err(|err| MpvError::SymbolLoadFailed {
        path: path.display().to_string(),
        symbol: err.symbol,
        detail: err.detail,
    })?;
    Ok(Lib {
        _library: library,
        api,
    })
}

/// Load `libmpv-2.dll`, searching the exe folder, `CARGO_MANIFEST_DIR`, the
/// current working directory, then every directory on `PATH`.
pub fn load_lib() -> Result<Arc<Lib>, MpvError> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        dirs.push(dir.to_path_buf());
    }
    dirs.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    if let Ok(cwd) = std::env::current_dir() {
        dirs.push(cwd);
    }
    if let Some(path_var) = std::env::var_os("PATH") {
        dirs.extend(std::env::split_paths(&path_var));
    }

    let mut searched: Vec<PathBuf> = Vec::new();
    let mut load_error: Option<MpvError> = None;
    for dir in dirs {
        let candidate = dir.join(DLL_NAME);
        if searched.contains(&candidate) {
            continue;
        }
        searched.push(candidate.clone());
        if !candidate.is_file() {
            continue;
        }
        match load_from_path(&candidate) {
            Ok(lib) => return Ok(Arc::new(lib)),
            Err(err) => {
                if load_error.is_none() {
                    load_error = Some(err);
                }
            }
        }
    }

    Err(load_error.unwrap_or(MpvError::DllNotFound { searched }))
}

/// Property/event value format, matching `enum mpv_format` values 5, 3, 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Double,
    Flag,
    String,
}

impl Format {
    fn as_mpv(self) -> c_int {
        match self {
            Format::Double => MPV_FORMAT_DOUBLE,
            Format::Flag => MPV_FORMAT_FLAG,
            Format::String => MPV_FORMAT_STRING,
        }
    }
}

/// A copied property value delivered by `MpvEvent::PropertyChange`.
#[derive(Debug, Clone, PartialEq)]
pub enum PropValue {
    Double(f64),
    Flag(bool),
    String(String),
    None,
}

/// An mpv event with all data copied out of libmpv-owned memory.
#[derive(Debug, Clone, PartialEq)]
pub enum MpvEvent {
    None,
    Shutdown,
    FileLoaded,
    EndFile {
        reason: i32,
        /// Empty when the event's error code is non-negative.
        error: String,
    },
    PropertyChange {
        id: u64,
        name: String,
        value: PropValue,
    },
    Other(i32),
}

/// OpenGL function loader used to initialize the mpv OpenGL renderer.
pub type GetProcAddress = Arc<dyn Fn(&CStr) -> *const c_void + Send + Sync>;

/// Error returned by the libmpv wrapper.
#[derive(Debug, Clone)]
pub enum MpvError {
    DllNotFound {
        searched: Vec<PathBuf>,
    },
    LoadFailed(String),
    SymbolLoadFailed {
        path: String,
        symbol: String,
        detail: String,
    },
    CreateFailed,
    EmptyCommand,
    NulInText(String),
    Mpv {
        code: i32,
        msg: String,
    },
}

impl MpvError {
    /// Human-readable message in `strings`' language, suitable for the UI.
    pub fn message(&self, strings: &Strings) -> String {
        match self {
            MpvError::DllNotFound { searched } => {
                let mut message = String::from(strings.mpv_dll_not_found);
                for path in searched {
                    message.push_str("\n  - ");
                    message.push_str(&path.display().to_string());
                }
                message
            }
            MpvError::LoadFailed(detail) => fill1(strings.mpv_load_failed, detail),
            MpvError::SymbolLoadFailed {
                path,
                symbol,
                detail,
            } => fill3(strings.mpv_symbol_failed, symbol, path, detail),
            MpvError::CreateFailed => strings.mpv_create_failed.to_string(),
            MpvError::EmptyCommand => strings.mpv_empty_command.to_string(),
            MpvError::NulInText(text) => fill1(strings.mpv_nul_text, text),
            MpvError::Mpv { code, msg } => fill2(strings.mpv_error, code, msg),
        }
    }
}

impl fmt::Display for MpvError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Default-language text for `{}`/`anyhow`; the UI uses `message(strings)`.
        f.write_str(&self.message(crate::i18n::default_language().strings))
    }
}

impl std::error::Error for MpvError {}

/// Convert `&str` to a NUL-terminated C string.
fn c_string(text: &str) -> Result<CString, MpvError> {
    CString::new(text).map_err(|_| MpvError::NulInText(text.to_string()))
}

/// Copy a (possibly null) C string owned by libmpv into a `String`.
///
/// # Safety
/// `ptr` must be null or point to a valid NUL-terminated string.
unsafe fn cstr_to_string(ptr: *const c_char) -> String {
    if ptr.is_null() {
        String::new()
    } else {
        unsafe { CStr::from_ptr(ptr) }
            .to_string_lossy()
            .into_owned()
    }
}

fn check(lib: &Lib, code: c_int) -> Result<(), MpvError> {
    if code < 0 {
        Err(lib.error(code))
    } else {
        Ok(())
    }
}

/// An initialized libmpv client handle.
pub struct Mpv {
    lib: Arc<Lib>,
    ctx: *mut MpvHandle,
    terminated: AtomicBool,
}

// libmpv's client API is internally synchronized; the handle may be used from
// any thread (e.g. commands from the UI thread, `wait_event` from an event
// thread).
unsafe impl Send for Mpv {}
unsafe impl Sync for Mpv {}

impl Mpv {
    /// Create a client with the app's default options.
    pub fn new(lib: Arc<Lib>) -> Result<Mpv, MpvError> {
        Self::new_with(lib, &[])
    }

    /// Create a client: apply the app's default options, then `overrides`,
    /// all via `mpv_set_option_string` before `mpv_initialize`.
    pub fn new_with(lib: Arc<Lib>, overrides: &[(&str, &str)]) -> Result<Mpv, MpvError> {
        let ctx = unsafe { (lib.api.create)() };
        if ctx.is_null() {
            return Err(MpvError::CreateFailed);
        }

        let options = DEFAULT_OPTIONS
            .iter()
            .copied()
            .chain(overrides.iter().copied());
        let mut init_result = Ok(());
        for (name, value) in options {
            let result = c_string(name).and_then(|c_name| {
                let c_value = c_string(value)?;
                let code =
                    unsafe { (lib.api.set_option_string)(ctx, c_name.as_ptr(), c_value.as_ptr()) };
                check(&lib, code)
            });
            if let Err(err) = result {
                init_result = Err(err);
                break;
            }
        }
        if init_result.is_ok() {
            let code = unsafe { (lib.api.initialize)(ctx) };
            init_result = check(&lib, code);
        }
        if let Err(err) = init_result {
            unsafe { (lib.api.terminate_destroy)(ctx) };
            return Err(err);
        }

        Ok(Mpv {
            lib,
            ctx,
            terminated: AtomicBool::new(false),
        })
    }

    pub fn set_option_string(&self, name: &str, value: &str) -> Result<(), MpvError> {
        let c_name = c_string(name)?;
        let c_value = c_string(value)?;
        let code = unsafe {
            (self.lib.api.set_option_string)(self.ctx, c_name.as_ptr(), c_value.as_ptr())
        };
        check(&self.lib, code)
    }

    pub fn set_property_string(&self, name: &str, value: &str) -> Result<(), MpvError> {
        let c_name = c_string(name)?;
        let c_value = c_string(value)?;
        let code = unsafe {
            (self.lib.api.set_property_string)(self.ctx, c_name.as_ptr(), c_value.as_ptr())
        };
        check(&self.lib, code)
    }

    pub fn set_property_f64(&self, name: &str, value: f64) -> Result<(), MpvError> {
        let c_name = c_string(name)?;
        let mut data = value;
        let code = unsafe {
            (self.lib.api.set_property)(
                self.ctx,
                c_name.as_ptr(),
                MPV_FORMAT_DOUBLE,
                ptr::from_mut(&mut data).cast(),
            )
        };
        check(&self.lib, code)
    }

    pub fn set_property_flag(&self, name: &str, value: bool) -> Result<(), MpvError> {
        let c_name = c_string(name)?;
        let mut data: c_int = c_int::from(value);
        let code = unsafe {
            (self.lib.api.set_property)(
                self.ctx,
                c_name.as_ptr(),
                MPV_FORMAT_FLAG,
                ptr::from_mut(&mut data).cast(),
            )
        };
        check(&self.lib, code)
    }

    pub fn get_property_f64(&self, name: &str) -> Result<f64, MpvError> {
        let c_name = c_string(name)?;
        let mut data: f64 = 0.0;
        let code = unsafe {
            (self.lib.api.get_property)(
                self.ctx,
                c_name.as_ptr(),
                MPV_FORMAT_DOUBLE,
                ptr::from_mut(&mut data).cast(),
            )
        };
        check(&self.lib, code)?;
        Ok(data)
    }

    pub fn get_property_string(&self, name: &str) -> Result<String, MpvError> {
        let c_name = c_string(name)?;
        let mut data: *mut c_char = ptr::null_mut();
        let code = unsafe {
            (self.lib.api.get_property)(
                self.ctx,
                c_name.as_ptr(),
                MPV_FORMAT_STRING,
                ptr::from_mut(&mut data).cast(),
            )
        };
        check(&self.lib, code)?;
        if data.is_null() {
            return Ok(String::new());
        }
        let value = unsafe { cstr_to_string(data) };
        // MPV_FORMAT_STRING returns memory allocated by mpv; free it with mpv_free.
        unsafe { (self.lib.api.free)(data.cast()) };
        Ok(value)
    }

    pub fn command(&self, args: &[&str]) -> Result<(), MpvError> {
        if args.is_empty() {
            return Err(MpvError::EmptyCommand);
        }
        let c_args: Vec<CString> = args
            .iter()
            .map(|arg| c_string(arg))
            .collect::<Result<_, _>>()?;
        let mut ptrs: Vec<*const c_char> = c_args.iter().map(|arg| arg.as_ptr()).collect();
        ptrs.push(ptr::null());
        let code = unsafe { (self.lib.api.command)(self.ctx, ptrs.as_ptr()) };
        check(&self.lib, code)
    }

    pub fn observe_property(&self, id: u64, name: &str, format: Format) -> Result<(), MpvError> {
        let c_name = c_string(name)?;
        let code = unsafe {
            (self.lib.api.observe_property)(self.ctx, id, c_name.as_ptr(), format.as_mpv())
        };
        check(&self.lib, code)
    }

    /// Wait for the next event and copy its data into an owned `MpvEvent`.
    ///
    /// libmpv only keeps event memory valid until the next `mpv_wait_event`,
    /// command, or property call, so strings and values are copied here.
    pub fn wait_event(&self, timeout_secs: f64) -> MpvEvent {
        let event = unsafe { (self.lib.api.wait_event)(self.ctx, timeout_secs) };
        if event.is_null() {
            return MpvEvent::None;
        }
        let event = unsafe { &*event };
        match event.event_id {
            MPV_EVENT_NONE => MpvEvent::None,
            MPV_EVENT_SHUTDOWN => MpvEvent::Shutdown,
            MPV_EVENT_FILE_LOADED => MpvEvent::FileLoaded,
            MPV_EVENT_END_FILE => {
                if event.data.is_null() {
                    return MpvEvent::EndFile {
                        reason: 0,
                        error: String::new(),
                    };
                }
                let end_file = unsafe { &*(event.data as *const RawEventEndFile) };
                let error = if end_file.error >= 0 {
                    String::new()
                } else {
                    self.lib.error_string(end_file.error)
                };
                MpvEvent::EndFile {
                    reason: end_file.reason,
                    error,
                }
            }
            MPV_EVENT_PROPERTY_CHANGE => {
                if event.data.is_null() {
                    return MpvEvent::PropertyChange {
                        id: event.reply_userdata,
                        name: String::new(),
                        value: PropValue::None,
                    };
                }
                let prop = unsafe { &*(event.data as *const RawEventProperty) };
                let name = unsafe { cstr_to_string(prop.name) };
                let value = match prop.format {
                    MPV_FORMAT_DOUBLE if !prop.data.is_null() => {
                        PropValue::Double(unsafe { *(prop.data as *const f64) })
                    }
                    MPV_FORMAT_FLAG if !prop.data.is_null() => {
                        PropValue::Flag(unsafe { *(prop.data as *const c_int) } != 0)
                    }
                    MPV_FORMAT_STRING if !prop.data.is_null() => {
                        let text = unsafe { *(prop.data as *const *const c_char) };
                        PropValue::String(unsafe { cstr_to_string(text) })
                    }
                    _ => PropValue::None,
                };
                MpvEvent::PropertyChange {
                    id: event.reply_userdata,
                    name,
                    value,
                }
            }
            other => MpvEvent::Other(other),
        }
    }

    /// Create the OpenGL render context (an OpenGL context must be current).
    pub fn create_render_context(
        &self,
        get_proc: GetProcAddress,
    ) -> Result<RenderContext, MpvError> {
        let get_proc_ptr = Box::into_raw(Box::new(get_proc));
        let mut init = RawOpenglInitParams {
            get_proc_address: Some(get_proc_trampoline),
            get_proc_address_ctx: get_proc_ptr.cast(),
        };
        let mut params = [
            RawRenderParam {
                type_: MPV_RENDER_PARAM_API_TYPE,
                data: c"opengl".as_ptr().cast_mut().cast(),
            },
            RawRenderParam {
                type_: MPV_RENDER_PARAM_OPENGL_INIT_PARAMS,
                data: ptr::from_mut(&mut init).cast(),
            },
            RawRenderParam {
                type_: MPV_RENDER_PARAM_INVALID,
                data: ptr::null_mut(),
            },
        ];
        let mut ctx: *mut MpvRenderContext = ptr::null_mut();
        let code = unsafe {
            (self.lib.api.render_context_create)(&mut ctx, self.ctx, params.as_mut_ptr())
        };
        if code < 0 {
            unsafe { drop(Box::from_raw(get_proc_ptr)) };
            return Err(self.lib.error(code));
        }
        Ok(RenderContext {
            lib: Arc::clone(&self.lib),
            ctx,
            get_proc: get_proc_ptr,
            update_cb: Cell::new(ptr::null_mut()),
            freed: AtomicBool::new(false),
        })
    }

    /// Terminate and destroy the mpv core. Idempotent; `Drop` calls it when
    /// it has not run yet.
    pub fn destroy(&self) {
        if !self.terminated.swap(true, Ordering::AcqRel) {
            unsafe { (self.lib.api.terminate_destroy)(self.ctx) };
        }
    }
}

impl Drop for Mpv {
    fn drop(&mut self) {
        self.destroy();
    }
}

/// Heap-owned update callback state passed to libmpv as `callback_ctx`.
///
/// It lives at a stable address so `RenderContext` can be moved after
/// `set_update_callback` without invalidating the pointer libmpv holds.
struct UpdateCallback {
    cb: Mutex<Option<Box<dyn Fn() + Send + 'static>>>,
}

unsafe extern "C" fn update_trampoline(cb_ctx: *mut c_void) {
    if cb_ctx.is_null() {
        return;
    }
    let state = unsafe { &*(cb_ctx as *const UpdateCallback) };
    let guard = match state.cb.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    if let Some(cb) = guard.as_ref() {
        cb();
    }
}

unsafe extern "C" fn get_proc_trampoline(ctx: *mut c_void, name: *const c_char) -> *mut c_void {
    if ctx.is_null() || name.is_null() {
        return ptr::null_mut();
    }
    let get_proc = unsafe { &*(ctx as *const GetProcAddress) };
    let name = unsafe { CStr::from_ptr(name) };
    get_proc(name).cast_mut()
}

/// libmpv OpenGL render context; free it before destroying the `Mpv` core.
pub struct RenderContext {
    lib: Arc<Lib>,
    ctx: *mut MpvRenderContext,
    get_proc: *mut GetProcAddress,
    update_cb: Cell<*mut UpdateCallback>,
    freed: AtomicBool,
}

impl RenderContext {
    /// Store the repaint callback invoked by mpv when a new frame is ready.
    ///
    /// The box lives until the render context is freed. The callback runs on
    /// mpv's thread and must not call mpv API functions.
    pub fn set_update_callback(&self, cb: Box<dyn Fn() + Send + 'static>) {
        if self.freed.load(Ordering::Acquire) {
            return;
        }
        let state_ptr = self.update_cb.get();
        if state_ptr.is_null() {
            let state = Box::into_raw(Box::new(UpdateCallback {
                cb: Mutex::new(Some(cb)),
            }));
            self.update_cb.set(state);
            // libmpv may raise the callback from inside this call, so the
            // state must be installed before calling it.
            unsafe {
                (self.lib.api.render_context_set_update_callback)(
                    self.ctx,
                    Some(update_trampoline),
                    state.cast(),
                );
            }
        } else {
            let state = unsafe { &*state_ptr };
            let mut guard = match state.cb.lock() {
                Ok(guard) => guard,
                Err(poisoned) => poisoned.into_inner(),
            };
            *guard = Some(cb);
        }
    }

    /// Render the current frame into `fbo` (0 = default framebuffer).
    pub fn render(&self, fbo: i32, w: i32, h: i32, flip_y: bool) -> Result<(), MpvError> {
        let mut fbo = RawOpenglFbo {
            fbo,
            w,
            h,
            internal_format: 0,
        };
        let mut flip_y: c_int = c_int::from(flip_y);
        let mut params = [
            RawRenderParam {
                type_: MPV_RENDER_PARAM_OPENGL_FBO,
                data: ptr::from_mut(&mut fbo).cast(),
            },
            RawRenderParam {
                type_: MPV_RENDER_PARAM_FLIP_Y,
                data: ptr::from_mut(&mut flip_y).cast(),
            },
            RawRenderParam {
                type_: MPV_RENDER_PARAM_INVALID,
                data: ptr::null_mut(),
            },
        ];
        let code = unsafe { (self.lib.api.render_context_render)(self.ctx, params.as_mut_ptr()) };
        check(&self.lib, code)
    }

    /// Report that a rendered frame was presented (display swap).
    pub fn report_swap(&self) {
        if self.freed.load(Ordering::Acquire) {
            return;
        }
        unsafe { (self.lib.api.render_context_report_swap)(self.ctx) };
    }

    /// Free the mpv renderer state and its callback/GL-loader storage.
    pub fn free(self) {
        self.release();
    }

    fn release(&self) {
        if self.freed.swap(true, Ordering::AcqRel) {
            return;
        }
        unsafe { (self.lib.api.render_context_free)(self.ctx) };
        let update_cb = self.update_cb.replace(ptr::null_mut());
        if !update_cb.is_null() {
            unsafe { drop(Box::from_raw(update_cb)) };
        }
        if !self.get_proc.is_null() {
            unsafe { drop(Box::from_raw(self.get_proc)) };
        }
    }
}

impl Drop for RenderContext {
    fn drop(&mut self) {
        self.release();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id_strings() -> &'static Strings {
        crate::i18n::default_language().strings
    }

    fn en_strings() -> &'static Strings {
        crate::i18n::language("en").unwrap().strings
    }

    #[test]
    fn error_messages_follow_the_ui_language() {
        let dll = MpvError::DllNotFound {
            searched: vec![PathBuf::from(r"C:\a"), PathBuf::from(r"C:\b")],
        };
        for (strings, intro) in [
            (id_strings(), "tidak ditemukan"),
            (en_strings(), "not found"),
        ] {
            let msg = dll.message(strings);
            assert!(msg.contains(intro), "{msg}");
            assert!(msg.contains(r"C:\a") && msg.contains(r"C:\b"), "{msg}");
            assert!(msg.contains("\n  - "), "{msg}");
        }
        assert!(dll.to_string().contains("tidak ditemukan"));

        let failed = MpvError::LoadFailed("boom".into());
        assert!(failed.message(id_strings()).contains("Gagal memuat"));
        let en = failed.message(en_strings());
        assert!(en.contains("Failed to load") && en.contains("boom"), "{en}");

        let symbol = MpvError::SymbolLoadFailed {
            path: "x.dll".into(),
            symbol: "mpv_create".into(),
            detail: "missing".into(),
        };
        let id = symbol.message(id_strings());
        assert!(
            id.contains("Simbol mpv_create") && id.contains("x.dll") && id.contains("missing"),
            "{id}"
        );
        let en = symbol.message(en_strings());
        assert!(
            en.contains("symbol mpv_create") && en.contains("x.dll") && en.contains("missing"),
            "{en}"
        );
        assert!(!en.contains("Simbol"), "{en}");

        let create = MpvError::CreateFailed;
        assert_ne!(create.message(id_strings()), create.message(en_strings()));
        let empty = MpvError::EmptyCommand;
        assert_ne!(empty.message(id_strings()), empty.message(en_strings()));
        let nul = MpvError::NulInText("a\0b".into());
        assert!(nul.message(id_strings()).contains("NUL"));
        assert!(nul.message(en_strings()).contains("NUL"));
        let mpv = MpvError::Mpv {
            code: -4,
            msg: "invalid parameter".into(),
        };
        let id = mpv.message(id_strings());
        assert!(id.contains("-4") && id.contains("Kesalahan mpv"), "{id}");
        let en = mpv.message(en_strings());
        assert!(
            en.contains("-4") && en.contains("mpv error") && en.contains("invalid parameter"),
            "{en}"
        );
        assert!(!en.contains("Kesalahan"), "{en}");
    }
}
