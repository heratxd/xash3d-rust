//! Port of `xash3d/engine/platform/android/vid_android.c` (390 lines).
//!
//! Android video backend: ANativeWindow / nanoGL / EGL entry points live
//! behind the local [`AndroidPlatform`] trait. The trait defaults are
//! inert neutral values (empty string, `0`, `None`, no-op — never a
//! panic), [`AndroidEglPlatform`] is the concrete platform: on Android it
//! calls the real EGL / `Android_*` JNI-helper / nanoGL symbols, on other
//! targets it is a logic-complete stateful impl returning the same
//! neutral values until configured/initialised. All pure mode/state
//! logic — display-size handling, window centre, extension gating, GL
//! config computation, swap-interval / fullscreen state transitions — is
//! implemented for real and is testable through fake trait implementations.
//!
//! dedup-candidate types (also defined in other engine modules; unify in a
//! later pass): [`Rserr`] (`rserr_t`), [`GlConfig`] (subset of `glConfig`),
//! [`WindowState`] (`glState` + host window centre), [`SwapIntervalVar`],
//! [`IconSearch`] (`searchpath_t` subset), [`CvarSet`].

/// `rserr_t` from the C file. dedup-candidate: defined per-backend in C.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rserr {
    Ok,
    InvalidFullscreen,
    InvalidMode,
    Unknown,
}

impl Rserr {
    pub fn is_ok(self) -> bool {
        matches!(self, Rserr::Ok)
    }
    /// Numeric value in declaration order.
    pub fn code(self) -> i32 {
        match self {
            Rserr::Ok => 0,
            Rserr::InvalidFullscreen => 1,
            Rserr::InvalidMode => 2,
            Rserr::Unknown => 3,
        }
    }
}

/// Which `pglGetString` selector is requested.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlStringKind {
    Vendor,
    Renderer,
    Version,
    Extensions,
}

/// `pglGetIntegerv` / `pglGetFloatv` selectors used by this backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlPname {
    MaxTextureUnitsArb,
    MaxCubeMapTextureSizeArb,
    MaxTextureSize,
    MaxVertexUniformComponentsArb,
    MaxVertexAttribsArb,
    MaxTextureMaxAnisotropyExt,
    MaxTextureLodBiasExt,
}

/// Everything the C backend reaches outside itself: `ANativeWindow`
/// screen queries, title/icon setters, `Android_SwapInterval`,
/// `Android_InitGL`/`Android_ShutdownGL`, nanoGL init/proc lookup and the
/// `pglGet*` queries, plus the gamma builder, cvar float setter and
/// `SCR_VidInit` used along the way.
///
/// Every method has an inert neutral default (no-op setters, `(0, 0)`
/// screen, empty string, `0` / `0.0` GL query answers, `None` proc
/// address) so a backend overrides only what it implements and no call
/// through the default ever panics. Those defaults are the desktop-safe
/// "unsupported platform" answers: [`compute_gl_init`] still runs its
/// real fallbacks on them (e.g. `max_2d_texture_size <= 0 -> 256`).
/// [`TodoPlatform`] is the pure inert implementation; the concrete real
/// platform is [`AndroidEglPlatform`].
pub trait AndroidPlatform {
    /// `Android_GetScreenRes(&w, &h)`.
    fn screen_res(&mut self) -> (i32, i32) {
        (0, 0)
    }
    /// `Android_SetTitle`.
    fn set_title(&mut self, _title: &str) {}
    /// `Android_SetIcon`.
    fn set_icon(&mut self, _path: &str) {}
    /// `Android_SwapInterval`.
    fn swap_interval(&mut self, _interval: i32) {}
    /// `Android_InitGL`.
    fn init_gl(&mut self) {}
    /// `Android_ShutdownGL` — only referenced from the disabled `#if 0`
    /// block in `GL_DeleteContext`, never called by active code.
    fn shutdown_gl(&mut self) {}
    /// `nanoGL_Init`.
    fn nano_gl_init(&mut self) {}
    /// `nanoGL_Destroy` — only referenced from the disabled `#if 0` block.
    fn nano_gl_destroy(&mut self) {}
    /// `nanoGL_GetProcAddress`.
    fn get_proc_address(&mut self, _name: &str) -> Option<usize> {
        None
    }
    /// `pglGetString`.
    fn get_string(&mut self, _kind: GlStringKind) -> String {
        String::new()
    }
    /// `pglGetIntegerv`.
    fn get_integerv(&mut self, _pname: GlPname) -> i32 {
        0
    }
    /// `pglGetFloatv`.
    fn get_floatv(&mut self, _pname: GlPname) -> f32 {
        0.0
    }
    /// `BuildGammaTable(vid_gamma, vid_texgamma)`.
    fn build_gamma_table(&mut self, _vid_gamma: f32, _vid_texgamma: f32) {}
    /// `Cvar_SetFloat`.
    fn cvar_set_float(&mut self, _name: &str, _value: f32) {}
    /// `SCR_VidInit`.
    fn scr_vid_init(&mut self) {}
}

/// Inert platform (name kept from PASS 1): every entry point uses the
/// trait's neutral defaults and never panics. Pure logic that never
/// touches the platform (context constants, fullscreen clearing) works
/// unchanged through it.
#[derive(Debug, Default, Clone, Copy)]
pub struct TodoPlatform;

impl AndroidPlatform for TodoPlatform {}

/// GL `pname` value for a [`GlStringKind`] selector, from GLES2 headers
/// (`GL_VENDOR 0x1F00`, `GL_RENDERER 0x1F01`, `GL_VERSION 0x1F02`,
/// `GL_EXTENSIONS 0x1F03`).
pub fn gl_string_kind_pname(kind: GlStringKind) -> u32 {
    match kind {
        GlStringKind::Vendor => 0x1F00,
        GlStringKind::Renderer => 0x1F01,
        GlStringKind::Version => 0x1F02,
        GlStringKind::Extensions => 0x1F03,
    }
}

/// GL `pname` value for a [`GlPname`] selector: `GL_MAX_TEXTURE_UNITS_ARB
/// 0x84E2`, `GL_MAX_CUBE_MAP_TEXTURE_SIZE 0x851C`, `GL_MAX_TEXTURE_SIZE
/// 0x0D33`, `GL_MAX_VERTEX_UNIFORM_COMPONENTS_ARB 0x8B4A`,
/// `GL_MAX_VERTEX_ATTRIBS_ARB 0x8869`,
/// `GL_MAX_TEXTURE_MAX_ANISOTROPY_EXT 0x84FF`,
/// `GL_MAX_TEXTURE_LOD_BIAS_EXT 0x84FD`.
pub fn gl_pname_value(pname: GlPname) -> u32 {
    match pname {
        GlPname::MaxTextureUnitsArb => 0x84E2,
        GlPname::MaxCubeMapTextureSizeArb => 0x851C,
        GlPname::MaxTextureSize => 0x0D33,
        GlPname::MaxVertexUniformComponentsArb => 0x8B4A,
        GlPname::MaxVertexAttribsArb => 0x8869,
        GlPname::MaxTextureMaxAnisotropyExt => 0x84FF,
        GlPname::MaxTextureLodBiasExt => 0x84FD,
    }
}

// Real EGL entry points used by the Android concrete platform. Evidence:
// `android_nosdl.c` (same engine build) includes <EGL/egl.h> and calls
// eglGetCurrentDisplay/eglGetCurrentSurface/eglSwapBuffers/eglSwapInterval
// directly against libEGL; eglGetProcAddress + eglGetCurrentContext are
// the libEGL symbols that let this port resolve glGetString/glGetIntegerv/
// glGetFloatv (the C `pglGet*` nanoGL pointers) and gate queries on a
// current context exactly as the C sequencing does (queries only run
// after GL_CreateContext/Android_InitGL).
#[cfg(target_os = "android")]
#[link(name = "EGL")]
extern "C" {
    fn eglGetProcAddress(proc_name: *const std::ffi::c_char) -> *mut std::ffi::c_void;
    fn eglGetCurrentContext() -> *mut std::ffi::c_void;
}

// Host-provided Android symbols the C backend links against. Evidence:
// android-main.h:31-43 declares Android_GetScreenRes/Android_SwapInterval/
// Android_InitGL/Android_ShutdownGL/Android_SetTitle/Android_SetIcon and
// android_nosdl.c defines them (lines 813/884/910/995/1008/1018) as thin
// JNI calls into the Java Activity (jni.width/jni.height are the screen
// size, set from the Java resize event). nanoGL_Init/nanoGL_Destroy/
// nanoGL_GetProcAddress come from <GL/nanogl.h> (vid_android.c:23), the
// xash nanoGL loader library — they are in neither libEGL nor libandroid,
// so they are declared here as host symbols exactly as the C object
// references them; nothing is stubbed from ANativeWindow because the C
// backend uses no ANativeWindow symbol at all (grep over
// engine/platform/android: 0 hits; the surface/activity is Java-owned).
#[cfg(target_os = "android")]
extern "C" {
    fn Android_GetScreenRes(width: *mut std::ffi::c_int, height: *mut std::ffi::c_int);
    fn Android_SetTitle(title: *const std::ffi::c_char);
    fn Android_SetIcon(path: *const std::ffi::c_char);
    fn Android_SwapInterval(interval: std::ffi::c_int);
    fn Android_InitGL() -> std::ffi::c_int;
    fn Android_ShutdownGL();
    fn nanoGL_Init();
    fn nanoGL_Destroy();
    fn nanoGL_GetProcAddress(name: *const std::ffi::c_char) -> *mut std::ffi::c_void;
}

/// `CString` truncated at the first NUL, as a C `const char*` argument
/// would be observed by the callee. Android only.
#[cfg(target_os = "android")]
fn c_string_no_nul(s: &str) -> std::ffi::CString {
    let end = s.as_bytes().iter().position(|&b| b == 0).unwrap_or(s.len());
    std::ffi::CString::new(&s.as_bytes()[..end])
        .unwrap_or_else(|_| std::ffi::CString::default())
}

/// Concrete platform (alias [`RealAndroidPlatform`]).
///
/// Android (`target_os = "android"`): every method performs the real
/// call in C sequencing order — `Android_*` JNI helpers and nanoGL for
/// init/title/icon/screen/swap, `eglGetProcAddress`-resolved
/// `glGetString`/`glGetIntegerv`/`glGetFloatv` for GL queries gated on
/// `eglGetCurrentContext() != EGL_NO_CONTEXT`, and `nanoGL_GetProcAddress`
/// with an `eglGetProcAddress` fallback (C: `vid_android.c:44`).
///
/// Other targets: logic-complete stateful impl with no platform calls
/// and no panics — results are the recorded state (screen cache,
/// title/icon strings, swap interval, init flags, gamma params, cvar
/// writes, configured GL query answers). GL queries are gated on
/// `nano_initialized` (C loads the `pgl*` pointers in `nanoGL_Init`,
/// and `GL_InitExtensions` only runs after `GL_CreateContext`), so
/// before init they return the neutral defaults (`""` / `0` / `0.0`)
/// and `get_proc_address` returns `None`; after init they return the
/// configured answers. This lets the full pure logic (mode changes,
/// extension gating, init fallbacks) run end-to-end on desktop.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct AndroidEglPlatform {
    /// Cached screen size (`jni.width/height` on Android; refreshed by
    /// `screen_res()` there, set directly via [`Self::set_screen_res`]
    /// elsewhere).
    pub cached_screen: (i32, i32),
    pub title: String,
    pub icon_path: String,
    pub last_swap_interval: Option<i32>,
    pub gl_initialized: bool,
    pub nano_initialized: bool,
    pub gamma: Option<(f32, f32)>,
    pub cvar_floats: Vec<(String, f32)>,
    pub scr_vid_init_calls: usize,
    // Configured GL query answers (desktop branch; on Android the real
    // GL calls above replace them).
    pub vendor_string: String,
    pub renderer_string: String,
    pub version_string: String,
    pub extensions_string: String,
    pub max_texture_units: i32,
    pub max_cube_map_texture_size: i32,
    pub max_texture_size: i32,
    pub max_vertex_uniform_components: i32,
    pub max_vertex_attribs: i32,
    pub max_texture_max_anisotropy: f32,
    pub max_texture_lod_bias: f32,
}

/// Alias for [`AndroidEglPlatform`].
pub type RealAndroidPlatform = AndroidEglPlatform;

impl AndroidEglPlatform {
    pub fn new() -> Self {
        Self::default()
    }
    /// Set the cached screen size (desktop; on Android the next
    /// `screen_res()` overwrites it from `Android_GetScreenRes`).
    pub fn set_screen_res(&mut self, width: i32, height: i32) {
        self.cached_screen = (width, height);
    }
    pub fn with_screen_res(mut self, width: i32, height: i32) -> Self {
        self.cached_screen = (width, height);
        self
    }
}

impl AndroidPlatform for AndroidEglPlatform {
    fn screen_res(&mut self) -> (i32, i32) {
        #[cfg(target_os = "android")]
        {
            let (mut w, mut h) = (0, 0);
            // SAFETY: Android_GetScreenRes(int*, int*) only stores through
            // both pointers (android_nosdl.c:813-816).
            unsafe {
                Android_GetScreenRes(&mut w, &mut h);
            }
            self.cached_screen = (w, h);
        }
        self.cached_screen
    }

    fn set_title(&mut self, title: &str) {
        self.title = title.to_string();
        #[cfg(target_os = "android")]
        {
            let c = c_string_no_nul(title);
            // SAFETY: `c` is a valid NUL-terminated string for the call.
            unsafe {
                Android_SetTitle(c.as_ptr());
            }
        }
    }

    fn set_icon(&mut self, path: &str) {
        self.icon_path = path.to_string();
        #[cfg(target_os = "android")]
        {
            let c = c_string_no_nul(path);
            // SAFETY: as set_title.
            unsafe {
                Android_SetIcon(c.as_ptr());
            }
        }
    }

    fn swap_interval(&mut self, interval: i32) {
        self.last_swap_interval = Some(interval);
        #[cfg(target_os = "android")]
        {
            // C Android_SwapInterval (android_nosdl.c:995-1001) itself
            // gates on a valid native EGL surface (negl.valid) before
            // calling eglSwapInterval(negl.dpy, interval).
            // SAFETY: plain int argument.
            unsafe {
                Android_SwapInterval(interval);
            }
        }
    }

    fn init_gl(&mut self) {
        #[cfg(target_os = "android")]
        {
            // SAFETY: no arguments; returns qboolean (c_int) from the
            // Java createGLContext call (android_nosdl.c:889).
            let ok = unsafe { Android_InitGL() };
            self.gl_initialized = ok != 0;
        }
        #[cfg(not(target_os = "android"))]
        {
            self.gl_initialized = true;
        }
    }

    fn shutdown_gl(&mut self) {
        #[cfg(target_os = "android")]
        {
            // SAFETY: no arguments (android_nosdl.c:910-913).
            unsafe {
                Android_ShutdownGL();
            }
        }
        self.gl_initialized = false;
    }

    fn nano_gl_init(&mut self) {
        #[cfg(target_os = "android")]
        {
            // SAFETY: no arguments; loads the pgl* GL entry points.
            unsafe {
                nanoGL_Init();
            }
        }
        self.nano_initialized = true;
    }

    fn nano_gl_destroy(&mut self) {
        #[cfg(target_os = "android")]
        {
            // SAFETY: no arguments.
            unsafe {
                nanoGL_Destroy();
            }
        }
        self.nano_initialized = false;
    }

    fn get_proc_address(&mut self, name: &str) -> Option<usize> {
        #[cfg(target_os = "android")]
        {
            let c = c_string_no_nul(name);
            // SAFETY: `c` valid NUL-terminated for both calls.
            let ptr = unsafe { nanoGL_GetProcAddress(c.as_ptr()) };
            if !ptr.is_null() {
                return Some(ptr as usize);
            }
            // Fallback to the EGL loader (same symbol class the C
            // Android_UpdateSurface path uses natively).
            let ptr = unsafe { eglGetProcAddress(c.as_ptr()) };
            if ptr.is_null() {
                None
            } else {
                Some(ptr as usize)
            }
        }
        #[cfg(not(target_os = "android"))]
        {
            let _ = name;
            None
        }
    }

    fn get_string(&mut self, kind: GlStringKind) -> String {
        #[cfg(target_os = "android")]
        {
            // C queries pglGetString only after a context exists
            // (GL_CreateContext -> GL_InitExtensions sequencing).
            // SAFETY: eglGetCurrentContext has no arguments.
            if unsafe { eglGetCurrentContext() }.is_null() {
                return String::new();
            }
            type GlGetStringFn = unsafe extern "C" fn(u32) -> *const u8;
            let proc = std::ffi::CString::new("glGetString")
                .expect("static name has no NUL");
            // SAFETY: proc is a valid NUL-terminated proc name.
            let raw = unsafe { eglGetProcAddress(proc.as_ptr()) };
            if raw.is_null() {
                return String::new();
            }
            let f: GlGetStringFn = unsafe { std::mem::transmute(raw) };
            // SAFETY: f is glGetString resolved from libEGL with a
            // current context; returned pointer is a static GL string
            // or null.
            let ptr = unsafe { f(gl_string_kind_pname(kind)) };
            if ptr.is_null() {
                String::new()
            } else {
                // SAFETY: GL strings returned by glGetString are
                // NUL-terminated and outlive the call.
                unsafe { std::ffi::CStr::from_ptr(ptr as *const std::ffi::c_char) }
                    .to_string_lossy()
                    .into_owned()
            }
        }
        #[cfg(not(target_os = "android"))]
        {
            if !self.nano_initialized {
                return String::new();
            }
            match kind {
                GlStringKind::Vendor => self.vendor_string.clone(),
                GlStringKind::Renderer => self.renderer_string.clone(),
                GlStringKind::Version => self.version_string.clone(),
                GlStringKind::Extensions => self.extensions_string.clone(),
            }
        }
    }

    fn get_integerv(&mut self, pname: GlPname) -> i32 {
        #[cfg(target_os = "android")]
        {
            if unsafe { eglGetCurrentContext() }.is_null() {
                return 0;
            }
            type GlGetIntegervFn = unsafe extern "C" fn(u32, *mut i32);
            let proc = std::ffi::CString::new("glGetIntegerv")
                .expect("static name has no NUL");
            let raw = unsafe { eglGetProcAddress(proc.as_ptr()) };
            if raw.is_null() {
                return 0;
            }
            let f: GlGetIntegervFn = unsafe { std::mem::transmute(raw) };
            let mut value: i32 = 0;
            // SAFETY: f is glGetIntegerv, &mut value is a valid GLint*.
            unsafe {
                f(gl_pname_value(pname), &mut value);
            }
            value
        }
        #[cfg(not(target_os = "android"))]
        {
            if !self.nano_initialized {
                return 0;
            }
            match pname {
                GlPname::MaxTextureUnitsArb => self.max_texture_units,
                GlPname::MaxCubeMapTextureSizeArb => self.max_cube_map_texture_size,
                GlPname::MaxTextureSize => self.max_texture_size,
                GlPname::MaxVertexUniformComponentsArb => {
                    self.max_vertex_uniform_components
                }
                GlPname::MaxVertexAttribsArb => self.max_vertex_attribs,
                GlPname::MaxTextureMaxAnisotropyExt => 0,
                GlPname::MaxTextureLodBiasExt => 0,
            }
        }
    }

    fn get_floatv(&mut self, pname: GlPname) -> f32 {
        #[cfg(target_os = "android")]
        {
            if unsafe { eglGetCurrentContext() }.is_null() {
                return 0.0;
            }
            type GlGetFloatvFn = unsafe extern "C" fn(u32, *mut f32);
            let proc = std::ffi::CString::new("glGetFloatv")
                .expect("static name has no NUL");
            let raw = unsafe { eglGetProcAddress(proc.as_ptr()) };
            if raw.is_null() {
                return 0.0;
            }
            let f: GlGetFloatvFn = unsafe { std::mem::transmute(raw) };
            let mut value: f32 = 0.0;
            // SAFETY: f is glGetFloatv, &mut value is a valid GLfloat*.
            unsafe {
                f(gl_pname_value(pname), &mut value);
            }
            value
        }
        #[cfg(not(target_os = "android"))]
        {
            if !self.nano_initialized {
                return 0.0;
            }
            match pname {
                GlPname::MaxTextureMaxAnisotropyExt => {
                    self.max_texture_max_anisotropy
                }
                GlPname::MaxTextureLodBiasExt => self.max_texture_lod_bias,
                _ => 0.0,
            }
        }
    }

    fn build_gamma_table(&mut self, vid_gamma: f32, vid_texgamma: f32) {
        // The 256-entry table itself is engine-side BuildGammaTable
        // (common code, not in vid_android.c); the platform boundary
        // records the cvar values it is built from.
        self.gamma = Some((vid_gamma, vid_texgamma));
    }

    fn cvar_set_float(&mut self, name: &str, value: f32) {
        self.cvar_floats.push((name.to_string(), value));
    }

    fn scr_vid_init(&mut self) {
        self.scr_vid_init_calls += 1;
    }
}

/// Extension ids manipulated by this backend, in `GL_EXTCOUNT` array order
/// used for the fixed-size [`ExtensionSet`].
/// dedup-candidate: the engine-wide extension enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtId {
    OpenGl110,
    DrawRangeElementsExt,
    ArbMultTexture,
    EnvCombineExt,
    Dot3ArbExt,
    Texture3dExt,
    SgisMipmapsExt,
    ArbVertexBufferObjectExt,
    TexturecubemapExt,
    ArbSeamlessCubemap,
    AnisotropyExt,
    ExtPointParameters,
    ArbTextureNpotExt,
    TextureLodbias,
    TextureCompressionExt,
    CustomVertexArrayExt,
    ClampToEdgeExt,
    ClampTexBorderExt,
    BlendMinmaxExt,
    BlendSubtractExt,
    SeparateStencilExt,
    StencilTwosideExt,
    TextureEnvAddExt,
    ShaderObjectsExt,
    ShaderGlsl100Ext,
    VertexShaderExt,
    FragmentShaderExt,
    ShadowExt,
    ArbDepthFloatExt,
    OcclusionQueriesExt,
    DepthTexture,
}

impl ExtId {
    pub const COUNT: usize = 31;

    pub fn index(self) -> usize {
        self as usize
    }
}

/// `glConfig.extension[]` subset touched here. dedup-candidate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExtensionSet {
    bits: [bool; ExtId::COUNT],
}

impl Default for ExtensionSet {
    fn default() -> Self {
        Self {
            bits: [false; ExtId::COUNT],
        }
    }
}

impl ExtensionSet {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn set(&mut self, ext: ExtId, value: bool) {
        self.bits[ext.index()] = value;
    }
    /// Mirrors `GL_Support`.
    pub fn support(&self, ext: ExtId) -> bool {
        self.bits[ext.index()]
    }
    /// `Q_memset(glConfig.extension, 0, ...)` in `R_Free_OpenGL`.
    pub fn clear(&mut self) {
        self.bits = [false; ExtId::COUNT];
    }
    pub fn is_all_clear(&self) -> bool {
        self.bits.iter().all(|b| !b)
    }
}

/// Subset of `glConfig` filled by `GL_InitExtensions`.
/// dedup-candidate: the engine-wide `glconfig_t`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GlConfig {
    pub vendor_string: String,
    pub renderer_string: String,
    pub version_string: String,
    pub extensions_string: String,
    pub max_texture_units: i32,
    pub max_texture_coords: i32,
    pub max_cubemap_size: i32,
    pub max_2d_texture_size: i32,
    pub max_2d_rectangle_size: i32,
    pub tex_rectangle: i32,
    pub max_vertex_uniforms: i32,
    pub max_vertex_attribs: i32,
    pub max_texture_anisotropy: f32,
    pub max_texture_lodbias: f32,
}

/// Subset of `glState` plus the host window centre. dedup-candidate:
/// engine-wide `glState` / `host` state.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WindowState {
    pub width: i32,
    pub height: i32,
    pub full_screen: bool,
    pub wide_screen: bool,
    pub window_center_x: i32,
    pub window_center_y: i32,
    /// Last mode handed to `R_SaveVideoMode`.
    pub saved_mode: Option<(i32, i32)>,
}

/// `gl_swapInterval` cvar subset. dedup-candidate: engine cvar type.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SwapIntervalVar {
    pub modified: bool,
    pub integer: i32,
}

/// `searchpath_t` subset needed for the icon decision in `R_Init_OpenGL`.
/// dedup-candidate: engine filesystem types.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IconSearch {
    pub filename: String,
    pub is_pack: bool,
    pub is_wad: bool,
}

/// A cvar write performed during `GL_InitExtensions`.
/// dedup-candidate: engine cvar mutation records.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CvarSet {
    pub name: String,
    pub value: String,
    pub read_only: bool,
}

/// Outcome of [`gl_check_extension`], mirroring the three log/exit paths
/// (disabled-by-cvar, not-in-extension-string, enabled).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckOutcome {
    Disabled,
    Failed,
    Enabled,
}

/// `bound(min, value, max)` clamp for f32.
pub fn bound_f32(min: f32, value: f32, max: f32) -> f32 {
    if value < min {
        min
    } else if value > max {
        max
    } else {
        value
    }
}

/// True when `name` looks like a vendor extension (`GL_...` with '_' at
/// index 2 or 3, as in the C `name[2]=='_' || name[3]=='_'` test) and is
/// predicted-supported by presence in `extensions_string`. Short names
/// simply never match the underscore test (no UB read).
fn extension_name_predicted(name: &str, extensions_string: &str) -> bool {
    let bytes = name.as_bytes();
    let looks_vendor = bytes.get(2) == Some(&b'_') || bytes.get(3) == Some(&b'_');
    !looks_vendor || extensions_string.contains(name)
}

/// `GL_CheckExtension` (all C call sites pass a cvarname, so the cvar
/// branch always runs with `cvar_enabled` = the cvar's integer value):
/// disabled cvar, or global `gl_extensions` off for anything but
/// `GL_OPENGL_110`, forces the extension off; a vendor extension missing
/// from the GL extensions string fails; otherwise it is predicted on.
pub fn gl_check_extension(
    extensions: &mut ExtensionSet,
    name: &str,
    extensions_string: &str,
    cvar_enabled: bool,
    gl_extensions_enabled: bool,
    r_ext: ExtId,
) -> CheckOutcome {
    if !cvar_enabled || (!gl_extensions_enabled && r_ext != ExtId::OpenGl110) {
        extensions.set(r_ext, false);
        return CheckOutcome::Disabled;
    }
    extensions.set(r_ext, true);
    if !extension_name_predicted(name, extensions_string) {
        extensions.set(r_ext, false);
        return CheckOutcome::Failed;
    }
    extensions.set(r_ext, true);
    CheckOutcome::Enabled
}

/// `GL_GetProcAddress`: delegates to nanoGL, returns null on failure
/// (the C `MsgDev(D_ERROR, ...)` log line has no sink here).
pub fn gl_get_proc_address<P: AndroidPlatform>(platform: &mut P, name: &str) -> Option<usize> {
    platform.get_proc_address(name)
}

/// Raw values `GL_InitExtensions` would obtain via `pglGet*`.
#[derive(Debug, Clone, Default)]
pub struct GlInitQueries {
    pub vendor_string: String,
    pub renderer_string: String,
    pub version_string: String,
    pub extensions_string: String,
    pub max_texture_units: i32,
    pub max_cube_map_texture_size: i32,
    pub max_texture_anisotropy: f32,
    pub max_texture_lodbias: f32,
    pub max_2d_texture_size: i32,
    pub max_vertex_uniforms: i32,
    pub max_vertex_attribs: i32,
    /// Current `gl_texture_anisotropy` cvar value.
    pub texture_anisotropy_cvar: f32,
}

/// Result of `GL_InitExtensions`: filled config, extension flags, the
/// cvar writes, and the `glw_state`/`tr` frame counters set at the end.
#[derive(Debug, Clone, PartialEq)]
pub struct GlInitResult {
    pub config: GlConfig,
    pub extensions: ExtensionSet,
    pub clamped_anisotropy: f32,
    pub cvar_sets: Vec<CvarSet>,
    /// `Image_AddCmdFlags(IL_DDS_HARDWARE)` is raised iff
    /// `GL_TEXTURE_COMPRESSION_EXT` is supported (never, in this backend).
    pub add_hardware_dds_flag: bool,
    pub initialized: bool,
    pub framecount: i32,
    pub visframecount: i32,
}

/// Pure core of `GL_InitExtensions`: extension defaults exactly as in C,
/// `GL_CheckExtension` gating for cubemap / anisotropy / NPOT / LOD-bias /
/// depth-texture, the `max_2d_texture_size <= 0 -> 256` fallback, the
/// anisotropy clamp, and the trailing conditional overrides.
pub fn compute_gl_init(q: &GlInitQueries) -> GlInitResult {
    let mut ext = ExtensionSet::new();
    ext.set(ExtId::OpenGl110, true);

    ext.set(ExtId::DrawRangeElementsExt, true);
    ext.set(ExtId::ArbMultTexture, true);
    let max_texture_coords = q.max_texture_units;

    ext.set(ExtId::EnvCombineExt, true);
    ext.set(ExtId::Dot3ArbExt, true);
    ext.set(ExtId::Texture3dExt, false);
    ext.set(ExtId::SgisMipmapsExt, true);
    ext.set(ExtId::ArbVertexBufferObjectExt, true);

    // Hardware cubemaps: size only queried when supported.
    gl_check_extension(
        &mut ext,
        "GL_OES_texture_cube_map",
        &q.extensions_string,
        true,
        true,
        ExtId::TexturecubemapExt,
    );
    let max_cubemap_size = if ext.support(ExtId::TexturecubemapExt) {
        q.max_cube_map_texture_size
    } else {
        0
    };
    ext.set(ExtId::ArbSeamlessCubemap, false);

    let mut max_texture_anisotropy = 0.0f32;
    gl_check_extension(
        &mut ext,
        "GL_EXT_texture_filter_anisotropic",
        &q.extensions_string,
        true,
        true,
        ExtId::AnisotropyExt,
    );
    if ext.support(ExtId::AnisotropyExt) {
        max_texture_anisotropy = q.max_texture_anisotropy;
    }

    ext.set(ExtId::ExtPointParameters, false);
    gl_check_extension(
        &mut ext,
        "GL_OES_texture_npot",
        &q.extensions_string,
        true,
        true,
        ExtId::ArbTextureNpotExt,
    );

    let mut max_texture_lodbias = 0.0f32;
    gl_check_extension(
        &mut ext,
        "GL_EXT_texture_lod_bias",
        &q.extensions_string,
        true,
        true,
        ExtId::TextureLodbias,
    );
    if ext.support(ExtId::TextureLodbias) {
        max_texture_lodbias = q.max_texture_lodbias;
    }

    ext.set(ExtId::TextureCompressionExt, false);
    ext.set(ExtId::CustomVertexArrayExt, false);
    ext.set(ExtId::ClampToEdgeExt, true);
    ext.set(ExtId::ClampTexBorderExt, false);
    ext.set(ExtId::BlendMinmaxExt, false);
    ext.set(ExtId::BlendSubtractExt, false);
    ext.set(ExtId::SeparateStencilExt, false);
    ext.set(ExtId::StencilTwosideExt, false);
    ext.set(ExtId::TextureEnvAddExt, false);
    ext.set(ExtId::ShaderObjectsExt, false);
    ext.set(ExtId::ShaderGlsl100Ext, false);
    ext.set(ExtId::VertexShaderExt, false);
    ext.set(ExtId::FragmentShaderExt, false);
    ext.set(ExtId::ShadowExt, false);
    ext.set(ExtId::ArbDepthFloatExt, false);
    ext.set(ExtId::OcclusionQueriesExt, false);
    gl_check_extension(
        &mut ext,
        "GL_OES_depth_texture",
        &q.extensions_string,
        true,
        true,
        ExtId::DepthTexture,
    );

    let mut max_2d_texture_size = q.max_2d_texture_size;
    if max_2d_texture_size <= 0 {
        max_2d_texture_size = 256;
    }

    let clamped_anisotropy =
        bound_f32(0.0, q.texture_anisotropy_cvar, max_texture_anisotropy);

    // Software mipmap generator gives wrong NPOT results.
    if !ext.support(ExtId::SgisMipmapsExt) {
        ext.set(ExtId::ArbTextureNpotExt, false);
    }
    let add_hardware_dds_flag = ext.support(ExtId::TextureCompressionExt);

    GlInitResult {
        config: GlConfig {
            vendor_string: q.vendor_string.clone(),
            renderer_string: q.renderer_string.clone(),
            version_string: q.version_string.clone(),
            extensions_string: q.extensions_string.clone(),
            max_texture_units: q.max_texture_units,
            max_texture_coords,
            max_cubemap_size,
            max_2d_texture_size,
            max_2d_rectangle_size: 0,
            tex_rectangle: 0,
            max_vertex_uniforms: q.max_vertex_uniforms,
            max_vertex_attribs: q.max_vertex_attribs,
            max_texture_anisotropy,
            max_texture_lodbias,
        },
        extensions: ext,
        clamped_anisotropy,
        cvar_sets: vec![
            CvarSet {
                name: "gl_max_texture_size".to_string(),
                value: max_2d_texture_size.to_string(),
                read_only: false,
            },
            CvarSet {
                name: "gl_anisotropy".to_string(),
                // C: va("%f", ...) — six fractional digits.
                value: format!("{:.6}", clamped_anisotropy),
                read_only: false,
            },
            CvarSet {
                name: "gl_allow_mirrors".to_string(),
                value: "0".to_string(),
                read_only: true,
            },
        ],
        add_hardware_dds_flag,
        initialized: true,
        framecount: 1,
        visframecount: 1,
    }
}

/// `GL_InitExtensions` against a platform: fetches the GL strings and
/// limits (cube-map size / anisotropy / LOD-bias only when the matching
/// extension is predicted-supported, as in C), then runs the pure core.
pub fn gl_init_extensions<P: AndroidPlatform>(
    platform: &mut P,
    texture_anisotropy_cvar: f32,
) -> GlInitResult {
    let extensions_string = platform.get_string(GlStringKind::Extensions);
    let supports = |name: &str| extension_name_predicted(name, &extensions_string);
    let max_cube_map_texture_size = if supports("GL_OES_texture_cube_map") {
        platform.get_integerv(GlPname::MaxCubeMapTextureSizeArb)
    } else {
        0
    };
    let max_texture_anisotropy =
        if supports("GL_EXT_texture_filter_anisotropic") {
            platform.get_floatv(GlPname::MaxTextureMaxAnisotropyExt)
        } else {
            0.0
        };
    let max_texture_lodbias = if supports("GL_EXT_texture_lod_bias") {
        platform.get_floatv(GlPname::MaxTextureLodBiasExt)
    } else {
        0.0
    };
    let q = GlInitQueries {
        vendor_string: platform.get_string(GlStringKind::Vendor),
        renderer_string: platform.get_string(GlStringKind::Renderer),
        version_string: platform.get_string(GlStringKind::Version),
        extensions_string,
        max_texture_units: platform.get_integerv(GlPname::MaxTextureUnitsArb),
        max_cube_map_texture_size,
        max_texture_anisotropy,
        max_texture_lodbias,
        max_2d_texture_size: platform.get_integerv(GlPname::MaxTextureSize),
        max_vertex_uniforms: platform
            .get_integerv(GlPname::MaxVertexUniformComponentsArb),
        max_vertex_attribs: platform.get_integerv(GlPname::MaxVertexAttribsArb),
        texture_anisotropy_cvar,
    };
    compute_gl_init(&q)
}

/// `GL_UpdateSwapInterval`: applies (and clears `modified`) only when the
/// cvar changed; returns the applied interval.
pub fn gl_update_swap_interval<P: AndroidPlatform>(
    platform: &mut P,
    cvar: &mut SwapIntervalVar,
) -> Option<i32> {
    if cvar.modified {
        cvar.modified = false;
        platform.swap_interval(cvar.integer);
        Some(cvar.integer)
    } else {
        None
    }
}

/// `GL_ContextError`: empty in C.
pub fn gl_context_error() {}

/// `GL_SetupAttributes`: empty in C.
pub fn gl_setup_attributes() {}

/// `GL_CreateContext`: `nanoGL_Init()` then unconditional success.
pub fn gl_create_context<P: AndroidPlatform>(platform: &mut P) -> bool {
    platform.nano_gl_init();
    true
}

/// `GL_UpdateContext`: always succeeds on Android.
pub fn gl_update_context() -> bool {
    true
}

/// `GL_DeleteContext`: the nanoGL/Android shutdown calls sit under
/// `#if 0`, so this always reports failure and does nothing.
pub fn gl_delete_context() -> bool {
    false
}

/// `VID_EnumerateInstances`: Android exposes exactly one instance.
pub fn vid_enumerate_instances() -> u32 {
    1
}

/// `VID_StartupGamma`: builds the software gamma table from the cvars.
pub fn vid_startup_gamma<P: AndroidPlatform>(
    platform: &mut P,
    vid_gamma: f32,
    vid_texgamma: f32,
) {
    platform.build_gamma_table(vid_gamma, vid_texgamma);
}

/// `VID_CreateWindow`: no-op success on Android (window is the surface).
pub fn vid_create_window(_width: i32, _height: i32, _fullscreen: bool) -> bool {
    true
}

/// `VID_DestroyWindow`: clears fullscreen if set.
pub fn vid_destroy_window(state: &mut WindowState) {
    if state.full_screen {
        state.full_screen = false;
    }
}

/// `VID_SetScreenResolution`: unsupported on Android.
pub fn vid_set_screen_resolution(_width: i32, _height: i32) -> bool {
    false
}

/// `VID_RestoreScreenResolution`: empty in C.
pub fn vid_restore_screen_resolution() {}

/// Record returned by [`r_change_display_settings_fast`].
#[derive(Debug, Clone, PartialEq)]
pub struct FastChangeResult {
    pub width: i32,
    pub height: i32,
    pub cvar_sets: Vec<(String, f32)>,
}

/// `R_ChangeDisplaySettingsFast`: writes `width`/`height` cvars, updates
/// state and window centre (integer halves), forces widescreen, then
/// re-runs `SCR_VidInit` via the platform.
pub fn r_change_display_settings_fast<P: AndroidPlatform>(
    platform: &mut P,
    state: &mut WindowState,
    width: i32,
    height: i32,
) -> FastChangeResult {
    platform.cvar_set_float("width", width as f32);
    platform.cvar_set_float("height", height as f32);

    state.width = width;
    state.height = height;
    state.window_center_x = width / 2;
    state.window_center_y = height / 2;
    state.wide_screen = true;

    platform.scr_vid_init();

    FastChangeResult {
        width,
        height,
        cvar_sets: vec![
            ("width".to_string(), width as f32),
            ("height".to_string(), height as f32),
        ],
    }
}

/// `R_ChangeDisplaySettings`: the requested size/fullscreen are
/// discarded — the real size always comes from `Android_GetScreenRes`.
/// Saves that mode (`R_SaveVideoMode`), recentres, forces widescreen,
/// and always returns `rserr_ok` on this backend.
pub fn r_change_display_settings<P: AndroidPlatform>(
    platform: &mut P,
    state: &mut WindowState,
    _width: i32,
    _height: i32,
    _fullscreen: bool,
) -> Rserr {
    let (width, height) = platform.screen_res();
    state.saved_mode = Some((width, height));
    state.width = width;
    state.height = height;
    state.window_center_x = width / 2;
    state.window_center_y = height / 2;
    state.wide_screen = true;
    Rserr::Ok
}

/// `VID_SetMode`: queries the screen size, applies it via
/// [`r_change_display_settings`], always returns true.
pub fn vid_set_mode<P: AndroidPlatform>(platform: &mut P, state: &mut WindowState) -> bool {
    let (width, height) = platform.screen_res();
    let _ = r_change_display_settings(platform, state, width, height, false);
    true
}

/// `va("%s/%s%s", host.rootdir, search->filename, GI->iconpath)`.
pub fn build_icon_path(rootdir: &str, filename: &str, iconpath: &str) -> String {
    format!("{}/{}{}", rootdir, filename, iconpath)
}

/// Icon is used only for an unpacked, non-WAD search hit.
pub fn icon_search_usable(search: Option<&IconSearch>) -> bool {
    matches!(search, Some(s) if !s.is_pack && !s.is_wad)
}

/// `R_Init_OpenGL`: sets the icon when a loose icon file was found, sets
/// the title, builds gamma, calls `Android_InitGL`, then `VID_SetMode`
/// (whose result is returned).
pub fn r_init_open_gl<P: AndroidPlatform>(
    platform: &mut P,
    state: &mut WindowState,
    search: Option<&IconSearch>,
    rootdir: &str,
    iconpath: &str,
    title: &str,
    vid_gamma: f32,
    vid_texgamma: f32,
) -> bool {
    if icon_search_usable(search) {
        let found = search.expect("usable implies Some");
        let path = build_icon_path(rootdir, &found.filename, iconpath);
        platform.set_icon(&path);
    }
    platform.set_title(title);
    vid_startup_gamma(platform, vid_gamma, vid_texgamma);
    platform.init_gl();
    vid_set_mode(platform, state)
}

/// `R_Free_OpenGL`: delete context (no-op here), destroy window, clear
/// all extension flags, mark uninitialized.
pub fn r_free_open_gl(
    state: &mut WindowState,
    extensions: &mut ExtensionSet,
    initialized: &mut bool,
) {
    let _ = gl_delete_context();
    vid_destroy_window(state);
    extensions.clear();
    *initialized = false;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct FakePlatform {
        screen: (i32, i32),
        proc_addr: Option<usize>,
        title: Option<String>,
        icon: Option<String>,
        swap_calls: Vec<i32>,
        init_gl_calls: usize,
        nano_init_calls: usize,
        gamma: Option<(f32, f32)>,
        scr_calls: usize,
        cvar_floats: Vec<(String, f32)>,
        // GL query answers
        vendor: String,
        renderer: String,
        version: String,
        extensions_string: String,
        max_units: i32,
        max_cube: i32,
        max_aniso: f32,
        max_lodbias: f32,
        max_tex_size: i32,
        max_vert_uniforms: i32,
        max_vert_attribs: i32,
    }

    impl FakePlatform {
        fn new() -> Self {
            Self {
                screen: (1920, 1080),
                proc_addr: Some(0xdead),
                vendor: "Qualcomm".to_string(),
                renderer: "Adreno".to_string(),
                version: "OpenGL ES 3.0".to_string(),
                extensions_string:
                    "GL_OES_texture_cube_map GL_EXT_texture_filter_anisotropic \
                     GL_OES_texture_npot GL_EXT_texture_lod_bias GL_OES_depth_texture"
                        .to_string(),
                max_units: 8,
                max_cube: 4096,
                max_aniso: 16.0,
                max_lodbias: 2.5,
                max_tex_size: 2048,
                max_vert_uniforms: 224,
                max_vert_attribs: 16,
                ..Default::default()
            }
        }
    }

    impl AndroidPlatform for FakePlatform {
        fn screen_res(&mut self) -> (i32, i32) {
            self.screen
        }
        fn set_title(&mut self, title: &str) {
            self.title = Some(title.to_string());
        }
        fn set_icon(&mut self, path: &str) {
            self.icon = Some(path.to_string());
        }
        fn swap_interval(&mut self, interval: i32) {
            self.swap_calls.push(interval);
        }
        fn init_gl(&mut self) {
            self.init_gl_calls += 1;
        }
        fn nano_gl_init(&mut self) {
            self.nano_init_calls += 1;
        }
        fn get_proc_address(&mut self, _name: &str) -> Option<usize> {
            self.proc_addr
        }
        fn get_string(&mut self, kind: GlStringKind) -> String {
            match kind {
                GlStringKind::Vendor => self.vendor.clone(),
                GlStringKind::Renderer => self.renderer.clone(),
                GlStringKind::Version => self.version.clone(),
                GlStringKind::Extensions => self.extensions_string.clone(),
            }
        }
        fn get_integerv(&mut self, pname: GlPname) -> i32 {
            match pname {
                GlPname::MaxTextureUnitsArb => self.max_units,
                GlPname::MaxCubeMapTextureSizeArb => self.max_cube,
                GlPname::MaxTextureSize => self.max_tex_size,
                GlPname::MaxVertexUniformComponentsArb => self.max_vert_uniforms,
                GlPname::MaxVertexAttribsArb => self.max_vert_attribs,
                _ => 0,
            }
        }
        fn get_floatv(&mut self, pname: GlPname) -> f32 {
            match pname {
                GlPname::MaxTextureMaxAnisotropyExt => self.max_aniso,
                GlPname::MaxTextureLodBiasExt => self.max_lodbias,
                _ => 0.0,
            }
        }
        fn build_gamma_table(&mut self, vid_gamma: f32, vid_texgamma: f32) {
            self.gamma = Some((vid_gamma, vid_texgamma));
        }
        fn cvar_set_float(&mut self, name: &str, value: f32) {
            self.cvar_floats.push((name.to_string(), value));
        }
        fn scr_vid_init(&mut self) {
            self.scr_calls += 1;
        }
    }

    #[test]
    fn rserr_codes() {
        assert_eq!(Rserr::Ok.code(), 0);
        assert_eq!(Rserr::InvalidFullscreen.code(), 1);
        assert_eq!(Rserr::InvalidMode.code(), 2);
        assert_eq!(Rserr::Unknown.code(), 3);
        assert!(Rserr::Ok.is_ok());
        assert!(!Rserr::InvalidMode.is_ok());
    }

    #[test]
    fn context_constants() {
        let mut p = FakePlatform::new();
        assert!(gl_create_context(&mut p));
        assert_eq!(p.nano_init_calls, 1);
        assert!(gl_update_context());
        assert!(!gl_delete_context());
        gl_context_error();
        gl_setup_attributes();
    }

    #[test]
    fn proc_address_delegates() {
        let mut p = FakePlatform::new();
        assert_eq!(gl_get_proc_address(&mut p, "glFoo"), Some(0xdead));
        p.proc_addr = None;
        assert_eq!(gl_get_proc_address(&mut p, "glBar"), None);
    }

    #[test]
    fn check_extension_paths() {
        let mut ext = ExtensionSet::new();
        // Disabled by per-extension cvar.
        let out = gl_check_extension(
            &mut ext,
            "GL_OES_texture_cube_map",
            "GL_OES_texture_cube_map",
            false,
            true,
            ExtId::TexturecubemapExt,
        );
        assert_eq!(out, CheckOutcome::Disabled);
        assert!(!ext.support(ExtId::TexturecubemapExt));
        // Globally disabled, but GL_OPENGL_110 survives (C condition).
        let out = gl_check_extension(
            &mut ext,
            "GL_OES_texture_npot",
            "GL_OES_texture_npot",
            true,
            false,
            ExtId::ArbTextureNpotExt,
        );
        assert_eq!(out, CheckOutcome::Disabled);
        let out = gl_check_extension(
            &mut ext,
            "GL_VERSION_ES_1_0",
            "",
            true,
            false,
            ExtId::OpenGl110,
        );
        assert_ne!(out, CheckOutcome::Disabled);
        // Vendor extension absent from the string -> failed.
        let out = gl_check_extension(
            &mut ext,
            "GL_OES_depth_texture",
            "GL_OES_texture_npot",
            true,
            true,
            ExtId::DepthTexture,
        );
        assert_eq!(out, CheckOutcome::Failed);
        assert!(!ext.support(ExtId::DepthTexture));
        // Present -> enabled. Short name: no '_' at [2]/[3], never fails.
        let out = gl_check_extension(
            &mut ext,
            "GL_OES_texture_npot",
            "GL_OES_texture_npot",
            true,
            true,
            ExtId::ArbTextureNpotExt,
        );
        assert_eq!(out, CheckOutcome::Enabled);
        assert!(ext.support(ExtId::ArbTextureNpotExt));
        let out = gl_check_extension(
            &mut ext,
            "GL", "", true, true, ExtId::DepthTexture,
        );
        assert_eq!(out, CheckOutcome::Enabled);
    }

    #[test]
    fn init_extensions_full() {
        let mut p = FakePlatform::new();
        let r = gl_init_extensions(&mut p, 32.0);
        assert_eq!(r.config.vendor_string, "Qualcomm");
        assert_eq!(r.config.renderer_string, "Adreno");
        assert_eq!(r.config.max_texture_units, 8);
        assert_eq!(r.config.max_texture_coords, 8);
        assert_eq!(r.config.max_cubemap_size, 4096);
        assert_eq!(r.config.max_texture_anisotropy, 16.0);
        assert_eq!(r.config.max_texture_lodbias, 2.5);
        assert_eq!(r.config.max_2d_texture_size, 2048);
        assert_eq!(r.config.max_2d_rectangle_size, 0);
        assert_eq!(r.config.tex_rectangle, 0);
        assert_eq!(r.config.max_vertex_uniforms, 224);
        assert_eq!(r.config.max_vertex_attribs, 16);
        assert!(r.extensions.support(ExtId::OpenGl110));
        assert!(r.extensions.support(ExtId::SgisMipmapsExt));
        assert!(r.extensions.support(ExtId::ArbTextureNpotExt));
        assert!(r.extensions.support(ExtId::ClampToEdgeExt));
        assert!(r.extensions.support(ExtId::DepthTexture));
        assert!(!r.extensions.support(ExtId::Texture3dExt));
        assert!(!r.extensions.support(ExtId::TextureCompressionExt));
        assert!(!r.extensions.support(ExtId::ShaderGlsl100Ext));
        // Anisotropy cvar clamped to the queried max, mirrors read-only 0.
        assert_eq!(r.clamped_anisotropy, 16.0);
        assert_eq!(r.cvar_sets[0].name, "gl_max_texture_size");
        assert_eq!(r.cvar_sets[0].value, "2048");
        assert_eq!(r.cvar_sets[1].name, "gl_anisotropy");
        assert_eq!(r.cvar_sets[1].value, "16.000000");
        assert_eq!(r.cvar_sets[2].name, "gl_allow_mirrors");
        assert_eq!(r.cvar_sets[2].value, "0");
        assert!(r.cvar_sets[2].read_only);
        assert!(!r.add_hardware_dds_flag);
        assert!(r.initialized);
        assert_eq!((r.framecount, r.visframecount), (1, 1));
    }

    #[test]
    fn init_extensions_fallbacks() {
        let mut p = FakePlatform::new();
        p.max_tex_size = 0;
        p.extensions_string = "GL_OES_texture_npot".to_string();
        let r = gl_init_extensions(&mut p, 4.0);
        assert_eq!(r.config.max_2d_texture_size, 256);
        assert_eq!(r.config.max_cubemap_size, 0);
        assert_eq!(r.config.max_texture_anisotropy, 0.0);
        assert_eq!(r.clamped_anisotropy, 0.0);
        assert!(!r.extensions.support(ExtId::TexturecubemapExt));
        assert!(r.extensions.support(ExtId::ArbTextureNpotExt));
        assert!(!r.extensions.support(ExtId::DepthTexture));
    }

    #[test]
    fn swap_interval_only_when_modified() {
        let mut p = FakePlatform::new();
        let mut cvar = SwapIntervalVar {
            modified: false,
            integer: 1,
        };
        assert_eq!(gl_update_swap_interval(&mut p, &mut cvar), None);
        cvar.modified = true;
        cvar.integer = 0;
        assert_eq!(gl_update_swap_interval(&mut p, &mut cvar), Some(0));
        assert!(!cvar.modified);
        assert_eq!(p.swap_calls, vec![0]);
    }

    #[test]
    fn window_and_mode_constants() {
        assert_eq!(vid_enumerate_instances(), 1);
        assert!(vid_create_window(800, 600, true));
        assert!(!vid_set_screen_resolution(800, 600));
        vid_restore_screen_resolution();
        let mut s = WindowState {
            full_screen: true,
            ..Default::default()
        };
        vid_destroy_window(&mut s);
        assert!(!s.full_screen);
        // Already not fullscreen: still a no-op success path.
        vid_destroy_window(&mut s);
        assert!(!s.full_screen);
    }

    #[test]
    fn fast_change_sets_cvars_centre_and_widescreen() {
        let mut p = FakePlatform::new();
        let mut s = WindowState::default();
        let r = r_change_display_settings_fast(&mut p, &mut s, 1281, 721);
        assert_eq!((s.width, s.height), (1281, 721));
        assert_eq!((s.window_center_x, s.window_center_y), (640, 360));
        assert!(s.wide_screen);
        assert_eq!(
            p.cvar_floats,
            vec![
                ("width".to_string(), 1281.0),
                ("height".to_string(), 721.0),
            ]
        );
        assert_eq!(p.scr_calls, 1);
        assert_eq!(r.cvar_sets.len(), 2);
    }

    #[test]
    fn change_display_ignores_requested_mode() {
        let mut p = FakePlatform::new();
        let mut s = WindowState::default();
        let err = r_change_display_settings(&mut p, &mut s, 640, 480, true);
        assert_eq!(err, Rserr::Ok);
        assert_eq!(s.saved_mode, Some((1920, 1080)));
        assert_eq!((s.width, s.height), (1920, 1080));
        assert_eq!((s.window_center_x, s.window_center_y), (960, 540));
        assert!(s.wide_screen);
        assert!(!s.full_screen);
    }

    #[test]
    fn vid_set_mode_and_gamma() {
        let mut p = FakePlatform::new();
        let mut s = WindowState::default();
        assert!(vid_set_mode(&mut p, &mut s));
        assert_eq!(s.saved_mode, Some((1920, 1080)));
        vid_startup_gamma(&mut p, 2.2, 1.0);
        assert_eq!(p.gamma, Some((2.2, 1.0)));
    }

    #[test]
    fn init_open_gl_icon_rules() {
        let loose = IconSearch {
            filename: "gfx/".to_string(),
            is_pack: false,
            is_wad: false,
        };
        assert!(icon_search_usable(Some(&loose)));
        let packed = IconSearch {
            is_pack: true,
            ..loose.clone()
        };
        assert!(!icon_search_usable(Some(&packed)));
        assert!(!icon_search_usable(None));
        assert_eq!(
            build_icon_path("/xash", "gfx/", "icon.png"),
            "/xash/gfx/icon.png"
        );

        let mut p = FakePlatform::new();
        let mut s = WindowState::default();
        assert!(r_init_open_gl(
            &mut p,
            &mut s,
            Some(&packed),
            "/xash",
            "icon.png",
            "Xash3D",
            1.0,
            1.0,
        ));
        assert_eq!(p.icon, None);
        assert_eq!(p.title.as_deref(), Some("Xash3D"));
        assert_eq!(p.gamma, Some((1.0, 1.0)));
        assert_eq!(p.init_gl_calls, 1);
        assert_eq!(s.saved_mode, Some((1920, 1080)));

        let mut p = FakePlatform::new();
        let mut s = WindowState::default();
        assert!(r_init_open_gl(
            &mut p,
            &mut s,
            Some(&loose),
            "/xash",
            "icon.png",
            "Xash3D",
            1.0,
            1.0,
        ));
        assert_eq!(p.icon.as_deref(), Some("/xash/gfx/icon.png"));
    }

    #[test]
    fn free_open_gl_clears_state() {
        let mut s = WindowState {
            full_screen: true,
            ..Default::default()
        };
        let mut ext = ExtensionSet::new();
        ext.set(ExtId::OpenGl110, true);
        ext.set(ExtId::DepthTexture, true);
        let mut initialized = true;
        r_free_open_gl(&mut s, &mut ext, &mut initialized);
        assert!(!s.full_screen);
        assert!(ext.is_all_clear());
        assert!(!initialized);
    }

    #[test]
    fn todo_platform_defaults_are_inert_neutral() {
        let mut p = TodoPlatform;
        assert_eq!(p.screen_res(), (0, 0));
        assert_eq!(p.get_proc_address("glFoo"), None);
        assert_eq!(p.get_string(GlStringKind::Vendor), "");
        assert_eq!(p.get_integerv(GlPname::MaxTextureSize), 0);
        assert_eq!(p.get_floatv(GlPname::MaxTextureMaxAnisotropyExt), 0.0);
        // Setters are no-ops, never panics.
        p.set_title("x");
        p.set_icon("/i.png");
        p.swap_interval(0);
        p.init_gl();
        p.shutdown_gl();
        p.nano_gl_init();
        p.nano_gl_destroy();
        p.build_gamma_table(2.2, 1.0);
        p.cvar_set_float("width", 800.0);
        p.scr_vid_init();
        // Pure logic over neutral answers keeps its real fallbacks.
        let r = gl_init_extensions(&mut p, 4.0);
        assert_eq!(r.config.max_2d_texture_size, 256);
        assert!(r.initialized);
    }

    #[test]
    fn gl_pname_values_match_gles_headers() {
        assert_eq!(gl_string_kind_pname(GlStringKind::Vendor), 0x1F00);
        assert_eq!(gl_string_kind_pname(GlStringKind::Renderer), 0x1F01);
        assert_eq!(gl_string_kind_pname(GlStringKind::Version), 0x1F02);
        assert_eq!(gl_string_kind_pname(GlStringKind::Extensions), 0x1F03);
        assert_eq!(gl_pname_value(GlPname::MaxTextureUnitsArb), 0x84E2);
        assert_eq!(gl_pname_value(GlPname::MaxCubeMapTextureSizeArb), 0x851C);
        assert_eq!(gl_pname_value(GlPname::MaxTextureSize), 0x0D33);
        assert_eq!(
            gl_pname_value(GlPname::MaxVertexUniformComponentsArb),
            0x8B4A
        );
        assert_eq!(gl_pname_value(GlPname::MaxVertexAttribsArb), 0x8869);
        assert_eq!(
            gl_pname_value(GlPname::MaxTextureMaxAnisotropyExt),
            0x84FF
        );
        assert_eq!(gl_pname_value(GlPname::MaxTextureLodBiasExt), 0x84FD);
    }

    #[test]
    fn android_egl_platform_desktop_state_and_gating() {
        let mut p = AndroidEglPlatform::new().with_screen_res(1280, 720);
        // Before nanoGL init: GL queries gated off (neutral answers),
        // proc lookup unsupported — no panics anywhere.
        p.vendor_string = "Qualcomm".to_string();
        p.extensions_string = "GL_OES_texture_cube_map \
             GL_EXT_texture_filter_anisotropic GL_OES_texture_npot \
             GL_EXT_texture_lod_bias GL_OES_depth_texture"
            .to_string();
        p.max_texture_units = 8;
        p.max_cube_map_texture_size = 4096;
        p.max_texture_size = 2048;
        p.max_vertex_uniform_components = 224;
        p.max_vertex_attribs = 16;
        p.max_texture_max_anisotropy = 16.0;
        p.max_texture_lod_bias = 2.5;
        assert_eq!(p.get_string(GlStringKind::Vendor), "");
        assert_eq!(p.get_integerv(GlPname::MaxTextureSize), 0);
        assert_eq!(p.get_floatv(GlPname::MaxTextureMaxAnisotropyExt), 0.0);
        assert_eq!(p.get_proc_address("glGetString"), None);
        assert!(!p.nano_initialized && !p.gl_initialized);

        // GL_CreateContext sequencing: nanoGL_Init loads pgl* pointers.
        assert!(gl_create_context(&mut p));
        assert!(p.nano_initialized);
        assert_eq!(p.get_string(GlStringKind::Vendor), "Qualcomm");
        assert_eq!(p.get_integerv(GlPname::MaxTextureSize), 2048);

        // Full GL_InitExtensions through the concrete platform.
        let r = gl_init_extensions(&mut p, 32.0);
        assert_eq!(r.config.max_cubemap_size, 4096);
        assert_eq!(r.config.max_texture_anisotropy, 16.0);
        assert_eq!(r.config.max_texture_lodbias, 2.5);
        assert_eq!(r.config.max_2d_texture_size, 2048);
        assert_eq!(r.clamped_anisotropy, 16.0);
        assert!(r.extensions.support(ExtId::DepthTexture));

        // Init/free sequencing setters record state; shutdown clears.
        p.set_title("Xash3D");
        p.set_icon("/xash/gfx/icon.png");
        p.swap_interval(0);
        p.init_gl();
        p.build_gamma_table(2.2, 1.0);
        p.cvar_set_float("width", 1280.0);
        p.scr_vid_init();
        assert_eq!(p.title, "Xash3D");
        assert_eq!(p.icon_path, "/xash/gfx/icon.png");
        assert_eq!(p.last_swap_interval, Some(0));
        assert!(p.gl_initialized);
        assert_eq!(p.gamma, Some((2.2, 1.0)));
        assert_eq!(p.cvar_floats, vec![("width".to_string(), 1280.0)]);
        assert_eq!(p.scr_vid_init_calls, 1);
        p.shutdown_gl();
        p.nano_gl_destroy();
        assert!(!p.gl_initialized && !p.nano_initialized);
        // Gated queries fall back to neutral again after destroy.
        assert_eq!(p.get_integerv(GlPname::MaxTextureSize), 0);
    }

    #[test]
    fn android_egl_platform_drives_mode_and_init_paths() {
        let mut p = RealAndroidPlatform::new().with_screen_res(1920, 1080);
        let mut s = WindowState::default();
        assert_eq!(p.screen_res(), (1920, 1080));
        // R_Init_OpenGL order: icon (loose only) -> title -> gamma ->
        // Android_InitGL -> VID_SetMode (screen_res + save + centre).
        let loose = IconSearch {
            filename: "gfx/".to_string(),
            is_pack: false,
            is_wad: false,
        };
        assert!(r_init_open_gl(
            &mut p,
            &mut s,
            Some(&loose),
            "/xash",
            "icon.png",
            "Xash3D",
            1.0,
            1.0,
        ));
        assert_eq!(p.icon_path, "/xash/gfx/icon.png");
        assert_eq!(p.title, "Xash3D");
        assert!(p.gl_initialized);
        assert_eq!(s.saved_mode, Some((1920, 1080)));
        assert_eq!((s.window_center_x, s.window_center_y), (960, 540));

        // Fast change + free run through the concrete platform too.
        let r = r_change_display_settings_fast(&mut p, &mut s, 800, 600);
        assert_eq!((r.width, r.height), (800, 600));
        assert_eq!(p.scr_vid_init_calls, 1);
        let mut ext = ExtensionSet::new();
        ext.set(ExtId::OpenGl110, true);
        let mut initialized = true;
        r_free_open_gl(&mut s, &mut ext, &mut initialized);
        assert!(ext.is_all_clear() && !initialized);
    }

    #[test]
    fn bound_clamps() {
        assert_eq!(bound_f32(0.0, -1.0, 16.0), 0.0);
        assert_eq!(bound_f32(0.0, 4.0, 16.0), 4.0);
        assert_eq!(bound_f32(0.0, 99.0, 16.0), 16.0);
        assert_eq!(bound_f32(0.0, 4.0, 0.0), 0.0);
    }
}
