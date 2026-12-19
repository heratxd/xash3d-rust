//! W3-B077 — порт `xash3d/engine/platform/sdl/gl_sdl.c` (SDL GL backend).
//!
//! Реально: таблицы `dllfunc_t` (имена + слоты `GL_CALL_EX`), чистая
//! логика `GL_SetupAttributes` (план событий safe-режимов), пороги
//! `GL_DebugOutput`, предикты `GL_CheckExtension`, последовательности
//! `GL_InitExtensions{,BigGL,GLES}`, жизненный цикл контекста
//! (`Create/Update/Delete`, `R_Init/R_Free_OpenGL`, swap interval).
//! Все вызовы SDL/GL/движка — за локальными трейтами
//! [`SdlGlBackend`]/[`GlBackend`]/[`EngineHost`].
//!
//! REALIZATION: [`RealSdlGlBackend`] — прямой SDL2 FFI
//! (`extern "C"` + `#[link(name = "SDL2")]`, стиль W3-B079/W3-B003):
//! атрибуты/хинты, proc-адреса, load/unload библиотеки, создание/
//! удаление GL-контекста, make-current, swap interval, дисплей.
//! [`RealGlBackend`] — прямой GL FFI (`#[link(name = "GL")]`):
//! `glGetIntegerv/Floatv/String`, `glEnable`, ARB debug-output
//! (dlsym-резолв из libGL + реальный callback, форматирование —
//! чистый [`gl_debug_output`]). Дефолты всех трейтов — нейтральные
//! no-op/`0`/`None`/`Err("")` (статлесс `SdlGlBackend::get_error`/
//! `current_display_mode`/`bits_per_pixel` в дефолтах — реальный
//! SDL2/чистая формула, как в B079); [`TodoSdlGlBackend`] и др. —
//! пустые структуры на этих дефолтах. Фейки для тестов —
//! [`FakeSdlGlBackend`]/[`FakeGlBackend`]/[`FakeEngineHost`].
//! `EngineHost` остаётся интеграционным швом движка: реального
//! C-хоста у standalone-порта нет, поэтому у него только
//! нейтральные дефолты + фейк.
//!
//! dedup: [`GlConfig`]/[`GlwState`]/[`GlStateMinimal`]/[`FrameCounters`],
//! индексы расширений `GL_*`, уровни `D_*`, [`DllFunc`] — минимальные
//! локальные зеркала центральных типов (`gl_local.h`, `common.h`);
//! при интеграции заменить центральными.

use std::collections::{HashMap, HashSet};

// ---- dedup: константы из gl_sdl.c / gl_local.h / common.h ----
pub const SAFE_NO: i32 = 0;
pub const SAFE_NOACC: i32 = 1;
pub const SAFE_NODEPTH: i32 = 2;
pub const SAFE_NOATTRIB: i32 = 3;
pub const SAFE_DONTCARE: i32 = 4;
pub const D_INFO: i32 = 1;
pub const D_WARN: i32 = 2;
pub const D_ERROR: i32 = 3;
pub const D_AICONSOLE: i32 = 4;
pub const D_NOTE: i32 = 5;
/// WIN32-экспорты оригинала (дискретная видеокарта).
pub const NV_OPTIMUS_ENABLEMENT: u32 = 0x0000_0001;
pub const AMD_POWERXPRESS_REQUEST_HIGH_PERFORMANCE: i32 = 1;
pub const SDL_GL_CONTEXT_PROFILE_ES: i32 = 0x0004;
pub const SDL_GL_CONTEXT_DEBUG_FLAG: i32 = 0x0001;
pub const GL_TEXTURE_RECTANGLE_NV_VALUE: i32 = 0x84F5;
pub const GL_TEXTURE_RECTANGLE_EXT_VALUE: i32 = 0x84F6;
pub const GL_DEBUG_TYPE_ERROR_ARB_VALUE: u32 = 0x824C;
pub const GL_DEBUG_TYPE_DEPRECATED_BEHAVIOR_ARB_VALUE: u32 = 0x824D;
pub const GL_DEBUG_TYPE_UNDEFINED_BEHAVIOR_ARB_VALUE: u32 = 0x824E;
pub const GL_DEBUG_TYPE_PORTABILITY_ARB_VALUE: u32 = 0x824F;
pub const GL_DEBUG_TYPE_PERFORMANCE_ARB_VALUE: u32 = 0x8250;
pub const GL_DEBUG_TYPE_OTHER_ARB_VALUE: u32 = 0x8251;
pub const GL_DEBUG_OUTPUT_SYNCHRONOUS_ARB_VALUE: u32 = 0x8242;
pub const GL_DEBUG_SEVERITY_LOW_ARB_VALUE: u32 = 0x9148;
pub const GL_DONT_CARE_VALUE: u32 = 0x1100;
/// `SDL_INIT_VIDEO` (`SDL.h`).
pub const SDL_INIT_VIDEO: u32 = 0x0000_0020;
// `SDL_GLattr` (`SDL_video.h`, enum SDL_GLattr; только используемые) —
// значения сверены с /usr/include/SDL2/SDL_video.h (SDL 2.32).
pub const SDL_GL_RED_SIZE_VALUE: i32 = 0;
pub const SDL_GL_GREEN_SIZE_VALUE: i32 = 1;
pub const SDL_GL_BLUE_SIZE_VALUE: i32 = 2;
pub const SDL_GL_ALPHA_SIZE_VALUE: i32 = 3;
pub const SDL_GL_DOUBLEBUFFER_VALUE: i32 = 5;
pub const SDL_GL_DEPTH_SIZE_VALUE: i32 = 6;
pub const SDL_GL_STENCIL_SIZE_VALUE: i32 = 7;
pub const SDL_GL_MULTISAMPLEBUFFERS_VALUE: i32 = 13;
pub const SDL_GL_MULTISAMPLESAMPLES_VALUE: i32 = 14;
pub const SDL_GL_ACCELERATED_VISUAL_VALUE: i32 = 15;
pub const SDL_GL_CONTEXT_MAJOR_VERSION_VALUE: i32 = 17;
pub const SDL_GL_CONTEXT_MINOR_VERSION_VALUE: i32 = 18;
pub const SDL_GL_CONTEXT_EGL_VALUE: i32 = 19;
pub const SDL_GL_CONTEXT_FLAGS_VALUE: i32 = 20;
pub const SDL_GL_CONTEXT_PROFILE_MASK_VALUE: i32 = 21;

/// `SDL_BITSPERPIXEL(X)` = `((X >> 8) & 0xFF)` (`SDL_pixels.h`, чистая формула).
pub fn sdl_bits_per_pixel(format: u32) -> i32 {
    ((format >> 8) & 0xFF) as i32
}

/// dedup: enum расширений из `gl_local.h`, порядок 1-в-1.
pub const GL_OPENGL_110: usize = 0;
pub const GL_WGL_SWAPCONTROL: usize = 1;
pub const GL_WGL_PROCADDRESS: usize = 2;
pub const GL_HARDWARE_GAMMA_CONTROL: usize = 3;
pub const GL_ARB_VERTEX_BUFFER_OBJECT_EXT_IDX: usize = 4;
pub const GL_ENV_COMBINE_EXT: usize = 5;
pub const GL_ARB_MULTITEXTURE: usize = 6;
pub const GL_TEXTURECUBEMAP_EXT: usize = 7;
pub const GL_DOT3_ARB_EXT: usize = 8;
pub const GL_ANISOTROPY_EXT: usize = 9;
pub const GL_TEXTURE_LODBIAS: usize = 10;
pub const GL_OCCLUSION_QUERIES_EXT: usize = 11;
pub const GL_TEXTURE_COMPRESSION_EXT: usize = 12;
pub const GL_SHADER_GLSL100_EXT: usize = 13;
pub const GL_SGIS_MIPMAPS_EXT: usize = 14;
pub const GL_DRAW_RANGEELEMENTS_EXT: usize = 15;
pub const GL_LOCKARRAYS_EXT: usize = 16;
pub const GL_TEXTURE_3D_EXT: usize = 17;
pub const GL_CLAMPTOEDGE_EXT: usize = 18;
pub const GL_BLEND_MINMAX_EXT: usize = 19;
pub const GL_STENCILTWOSIDE_EXT: usize = 20;
pub const GL_BLEND_SUBTRACT_EXT: usize = 21;
pub const GL_SHADER_OBJECTS_EXT: usize = 22;
pub const GL_VERTEX_SHADER_EXT: usize = 23;
pub const GL_FRAGMENT_SHADER_EXT: usize = 24;
pub const GL_EXT_POINTPARAMETERS: usize = 25;
pub const GL_SEPARATESTENCIL_EXT: usize = 26;
pub const GL_ARB_TEXTURE_NPOT_EXT: usize = 27;
pub const GL_CUSTOM_VERTEX_ARRAY_EXT: usize = 28;
pub const GL_TEXTURE_ENV_ADD_EXT: usize = 29;
pub const GL_CLAMP_TEXBORDER_EXT: usize = 30;
pub const GL_ARB_TEXTURE_FLOAT_EXT: usize = 31;
pub const GL_ARB_DEPTH_FLOAT_EXT: usize = 32;
pub const GL_ARB_SEAMLESS_CUBEMAP: usize = 33;
pub const GL_DEPTH_TEXTURE: usize = 34;
pub const GL_DEBUG_OUTPUT: usize = 35;
pub const GL_SHADOW_EXT: usize = 36;
pub const GL_EXTCOUNT: usize = 37;
pub const GL_SHADER_GLSL100_EXT_IDX: usize = GL_SHADER_GLSL100_EXT;

/// C `atoi`: пропуск пробелов, знак, цифры; нет цифр -> 0.
pub fn atoi_c(s: &str) -> i32 {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() && (b[i] as char).is_whitespace() { i += 1; }
    let mut neg = false;
    if i < b.len() && (b[i] == b'-' || b[i] == b'+') { neg = b[i] == b'-'; i += 1; }
    let mut v: i64 = 0;
    let mut any = false;
    while i < b.len() && b[i].is_ascii_digit() {
        any = true;
        v = v.wrapping_mul(10).wrapping_add((b[i] - b'0') as i64);
        i += 1;
    }
    if !any { return 0; }
    let v = if neg { -v } else { v };
    v.clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

/// C `bound(min, x, max)` (сравнения как есть; NaN проходит насквозь).
pub fn bound<T: PartialOrd + Copy>(min: T, x: T, max: T) -> T {
    if x < min { min } else if x > max { max } else { x }
}

// ---- dedup: минимальные состояния ----
#[derive(Debug, Clone, PartialEq)]
pub struct GlConfig {
    pub vendor_string: String,
    pub renderer_string: String,
    pub version_string: String,
    pub extensions_string: String,
    pub extension: [bool; GL_EXTCOUNT],
    pub max_texture_units: i32,
    pub max_texture_coords: i32,
    pub max_teximage_units: i32,
    pub max_texture_units_cached: i32,
    pub max_2d_texture_size: i32,
    pub max_2d_rectangle_size: i32,
    pub max_3d_texture_size: i32,
    pub max_cubemap_size: i32,
    pub tex_rectangle: i32,
    pub max_texture_anisotropy: f32,
    pub max_texture_lodbias: f32,
    pub max_vertex_uniforms: i32,
    pub max_vertex_attribs: i32,
    pub color_bits: i32,
    pub alpha_bits: i32,
    pub depth_bits: i32,
    pub stencil_bits: i32,
    pub msaa_samples: i32,
}
impl Default for GlConfig {
    fn default() -> Self {
        Self {
            vendor_string: String::new(), renderer_string: String::new(),
            version_string: String::new(), extensions_string: String::new(),
            extension: [false; GL_EXTCOUNT],
            max_texture_units: 0, max_texture_coords: 0, max_teximage_units: 0,
            max_texture_units_cached: 0, max_2d_texture_size: 0, max_2d_rectangle_size: 0,
            max_3d_texture_size: 0, max_cubemap_size: 0, tex_rectangle: 0,
            max_texture_anisotropy: 0.0, max_texture_lodbias: 0.0,
            max_vertex_uniforms: 0, max_vertex_attribs: 0,
            color_bits: 0, alpha_bits: 0, depth_bits: 0, stencil_bits: 0, msaa_samples: 0,
        }
    }
}
impl GlConfig {
    pub fn set_extension(&mut self, idx: usize, enable: bool) {
        if idx < GL_EXTCOUNT { self.extension[idx] = enable; }
    }
    pub fn support(&self, idx: usize) -> bool {
        idx < GL_EXTCOUNT && self.extension[idx]
    }
    pub fn clear_extensions(&mut self) { self.extension = [false; GL_EXTCOUNT]; }
}

/// dedup: зеркало `glwstate_t` (контекст — непрозрачный хэндл SDL).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GlwState {
    pub context: Option<usize>,
    pub desktop_bits_pixel: i32,
    pub desktop_width: i32,
    pub desktop_height: i32,
    pub software: bool,
    pub initialized: bool,
    pub extended: bool,
    pub safe: i32,
}
/// dedup: единственное поле `glstate_t`, трогаемое этим файлом.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GlStateMinimal { pub stencil_enabled: bool }
/// dedup: `tr.framecount/visframecount`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FrameCounters { pub framecount: i32, pub visframecount: i32 }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SdlGlAttr {
    ContextProfileMask, ContextEgl, ContextMajorVersion, ContextMinorVersion,
    ContextFlags, DoubleBuffer, AcceleratedVisual, DepthSize, AlphaSize,
    RedSize, GreenSize, BlueSize, StencilSize, MultisampleBuffers, MultisampleSamples,
}
/// Маппинг [`SdlGlAttr`] в числовой `SDL_GLattr` для `SDL_GL_Set/GetAttribute`.
pub fn sdl_gl_attr_value(attr: SdlGlAttr) -> i32 {
    match attr {
        SdlGlAttr::ContextProfileMask => SDL_GL_CONTEXT_PROFILE_MASK_VALUE,
        SdlGlAttr::ContextEgl => SDL_GL_CONTEXT_EGL_VALUE,
        SdlGlAttr::ContextMajorVersion => SDL_GL_CONTEXT_MAJOR_VERSION_VALUE,
        SdlGlAttr::ContextMinorVersion => SDL_GL_CONTEXT_MINOR_VERSION_VALUE,
        SdlGlAttr::ContextFlags => SDL_GL_CONTEXT_FLAGS_VALUE,
        SdlGlAttr::DoubleBuffer => SDL_GL_DOUBLEBUFFER_VALUE,
        SdlGlAttr::AcceleratedVisual => SDL_GL_ACCELERATED_VISUAL_VALUE,
        SdlGlAttr::DepthSize => SDL_GL_DEPTH_SIZE_VALUE,
        SdlGlAttr::AlphaSize => SDL_GL_ALPHA_SIZE_VALUE,
        SdlGlAttr::RedSize => SDL_GL_RED_SIZE_VALUE,
        SdlGlAttr::GreenSize => SDL_GL_GREEN_SIZE_VALUE,
        SdlGlAttr::BlueSize => SDL_GL_BLUE_SIZE_VALUE,
        SdlGlAttr::StencilSize => SDL_GL_STENCIL_SIZE_VALUE,
        SdlGlAttr::MultisampleBuffers => SDL_GL_MULTISAMPLEBUFFERS_VALUE,
        SdlGlAttr::MultisampleSamples => SDL_GL_MULTISAMPLESAMPLES_VALUE,
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GlPname {
    MaxTextureUnitsArb, MaxTextureCoordsArb, MaxTexImageUnitsArb,
    MaxCubeMapTextureSizeArb, Max3dTextureSize, MaxTextureSize,
    MaxRectangleTextureSizeNv, MaxRectangleTextureSizeExt,
    MaxTextureMaxAnisotropyExt, MaxTextureLodBiasExt,
    MaxVertexUniformComponentsArb, MaxVertexAttribsArb,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GlStringName { Vendor, Renderer, Version, Extensions }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DisplayMode { pub w: i32, pub h: i32, pub format: u32, pub refresh_rate: i32 }

// ---- dedup: dllfunc_t и таблицы GL_CALL / GL_CALL_EX ----
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DllFunc { pub name: &'static str, pub slot: &'static str }
impl DllFunc {
    pub const fn call(name: &'static str) -> Self { Self { name, slot: name } }
    pub const fn call_ex(name: &'static str, slot: &'static str) -> Self { Self { name, slot } }
}
pub const OPENGL_110_FUNCS: &[DllFunc] = &[
    DllFunc::call("glClearColor"), DllFunc::call("glClear"), DllFunc::call("glAlphaFunc"),
    DllFunc::call("glBlendFunc"), DllFunc::call("glCullFace"), DllFunc::call("glDrawBuffer"),
    DllFunc::call("glReadBuffer"), DllFunc::call("glEnable"), DllFunc::call("glDisable"),
    DllFunc::call("glEnableClientState"), DllFunc::call("glDisableClientState"),
    DllFunc::call("glGetBooleanv"), DllFunc::call("glGetDoublev"), DllFunc::call("glGetFloatv"),
    DllFunc::call("glGetIntegerv"), DllFunc::call("glGetError"), DllFunc::call("glGetString"),
    DllFunc::call("glFinish"), DllFunc::call("glFlush"), DllFunc::call("glClearDepth"),
    DllFunc::call("glDepthFunc"), DllFunc::call("glDepthMask"), DllFunc::call("glDepthRange"),
    DllFunc::call("glFrontFace"), DllFunc::call("glDrawElements"), DllFunc::call("glDrawArrays"),
    DllFunc::call("glColorMask"), DllFunc::call("glIndexPointer"), DllFunc::call("glVertexPointer"),
    DllFunc::call("glNormalPointer"), DllFunc::call("glColorPointer"), DllFunc::call("glTexCoordPointer"),
    DllFunc::call("glArrayElement"), DllFunc::call("glColor3f"), DllFunc::call("glColor3fv"),
    DllFunc::call("glColor4f"), DllFunc::call("glColor4fv"), DllFunc::call("glColor3ub"),
    DllFunc::call("glColor4ub"), DllFunc::call("glColor4ubv"), DllFunc::call("glTexCoord1f"),
    DllFunc::call("glTexCoord2f"), DllFunc::call("glTexCoord3f"), DllFunc::call("glTexCoord4f"),
    DllFunc::call("glTexGenf"), DllFunc::call("glTexGenfv"), DllFunc::call("glTexGeni"),
    DllFunc::call("glVertex2f"), DllFunc::call("glVertex3f"), DllFunc::call("glVertex3fv"),
    DllFunc::call("glNormal3f"), DllFunc::call("glNormal3fv"), DllFunc::call("glBegin"),
    DllFunc::call("glEnd"), DllFunc::call("glLineWidth"), DllFunc::call("glPointSize"),
    DllFunc::call("glMatrixMode"), DllFunc::call("glOrtho"), DllFunc::call("glRasterPos2f"),
    DllFunc::call("glFrustum"), DllFunc::call("glViewport"), DllFunc::call("glPushMatrix"),
    DllFunc::call("glPopMatrix"), DllFunc::call("glPushAttrib"), DllFunc::call("glPopAttrib"),
    DllFunc::call("glLoadIdentity"), DllFunc::call("glLoadMatrixd"), DllFunc::call("glLoadMatrixf"),
    DllFunc::call("glMultMatrixd"), DllFunc::call("glMultMatrixf"), DllFunc::call("glRotated"),
    DllFunc::call("glRotatef"), DllFunc::call("glScaled"), DllFunc::call("glScalef"),
    DllFunc::call("glTranslated"), DllFunc::call("glTranslatef"), DllFunc::call("glReadPixels"),
    DllFunc::call("glDrawPixels"), DllFunc::call("glStencilFunc"), DllFunc::call("glStencilMask"),
    DllFunc::call("glStencilOp"), DllFunc::call("glClearStencil"), DllFunc::call("glIsEnabled"),
    DllFunc::call("glIsList"), DllFunc::call("glIsTexture"), DllFunc::call("glTexEnvf"),
    DllFunc::call("glTexEnvfv"), DllFunc::call("glTexEnvi"), DllFunc::call("glTexParameterf"),
    DllFunc::call("glTexParameterfv"), DllFunc::call("glTexParameteri"), DllFunc::call("glHint"),
    DllFunc::call("glPixelStoref"), DllFunc::call("glPixelStorei"), DllFunc::call("glGenTextures"),
    DllFunc::call("glDeleteTextures"), DllFunc::call("glBindTexture"), DllFunc::call("glTexImage1D"),
    DllFunc::call("glTexImage2D"), DllFunc::call("glTexSubImage1D"), DllFunc::call("glTexSubImage2D"),
    DllFunc::call("glCopyTexImage1D"), DllFunc::call("glCopyTexImage2D"),
    DllFunc::call("glCopyTexSubImage1D"), DllFunc::call("glCopyTexSubImage2D"),
    DllFunc::call("glScissor"), DllFunc::call("glGetTexEnviv"), DllFunc::call("glPolygonOffset"),
    DllFunc::call("glPolygonMode"), DllFunc::call("glPolygonStipple"), DllFunc::call("glClipPlane"),
    DllFunc::call("glGetClipPlane"), DllFunc::call("glShadeModel"), DllFunc::call("glFogfv"),
    DllFunc::call("glFogf"), DllFunc::call("glFogi"),
];
pub const POINT_PARAMETERS_FUNCS: &[DllFunc] = &[
    DllFunc::call("glPointParameterfEXT"), DllFunc::call("glPointParameterfvEXT")];
pub const DRAW_RANGE_ELEMENTS_FUNCS: &[DllFunc] = &[DllFunc::call("glDrawRangeElements")];
pub const DRAW_RANGE_ELEMENTS_EXT_FUNCS: &[DllFunc] = &[DllFunc::call("glDrawRangeElementsEXT")];
pub const DEBUG_OUTPUT_FUNCS: &[DllFunc] = &[
    DllFunc::call("glDebugMessageControlARB"), DllFunc::call("glDebugMessageInsertARB"),
    DllFunc::call("glDebugMessageCallbackARB"), DllFunc::call("glGetDebugMessageLogARB")];
pub const SGIS_MULTITEXTURE_FUNCS: &[DllFunc] = &[
    DllFunc::call("glSelectTextureSGIS"), DllFunc::call("glMTexCoord2fSGIS")];
pub const MULTITEXTURE_FUNCS: &[DllFunc] = &[
    DllFunc::call_ex("glMultiTexCoord1fARB", "glMultiTexCoord1f"),
    DllFunc::call_ex("glMultiTexCoord2fARB", "glMultiTexCoord2f"),
    DllFunc::call_ex("glMultiTexCoord3fARB", "glMultiTexCoord3f"),
    DllFunc::call_ex("glMultiTexCoord4fARB", "glMultiTexCoord4f"),
    DllFunc::call("glActiveTextureARB"),
    DllFunc::call_ex("glClientActiveTextureARB", "glClientActiveTexture"),
    // дубль оригинала как есть:
    DllFunc::call("glClientActiveTextureARB")];
pub const COMPILED_VERTEX_ARRAY_FUNCS: &[DllFunc] = &[
    DllFunc::call("glLockArraysEXT"), DllFunc::call("glUnlockArraysEXT")];
pub const TEXTURE3D_EXT_FUNCS: &[DllFunc] = &[
    DllFunc::call_ex("glTexImage3DEXT", "glTexImage3D"),
    DllFunc::call_ex("glTexSubImage3DEXT", "glTexSubImage3D"),
    DllFunc::call_ex("glCopyTexSubImage3DEXT", "glCopyTexSubImage3D")];
pub const ATI_SEPARATE_STENCIL_FUNCS: &[DllFunc] = &[
    DllFunc::call_ex("glStencilOpSeparateATI", "glStencilOpSeparate"),
    DllFunc::call_ex("glStencilFuncSeparateATI", "glStencilFuncSeparate")];
pub const GL2_SEPARATE_STENCIL_FUNCS: &[DllFunc] = &[
    DllFunc::call("glStencilOpSeparate"), DllFunc::call("glStencilFuncSeparate")];
pub const STENCILTWOSIDE_FUNCS: &[DllFunc] = &[DllFunc::call("glActiveStencilFaceEXT")];
pub const BLEND_EQUATION_FUNCS: &[DllFunc] = &[DllFunc::call("glBlendEquationEXT")];
pub const SHADER_OBJECTS_FUNCS: &[DllFunc] = &[
    DllFunc::call("glDeleteObjectARB"), DllFunc::call("glGetHandleARB"),
    DllFunc::call("glDetachObjectARB"), DllFunc::call("glCreateShaderObjectARB"),
    DllFunc::call("glShaderSourceARB"), DllFunc::call("glCompileShaderARB"),
    DllFunc::call("glCreateProgramObjectARB"), DllFunc::call("glAttachObjectARB"),
    DllFunc::call("glLinkProgramARB"), DllFunc::call("glUseProgramObjectARB"),
    DllFunc::call("glValidateProgramARB"), DllFunc::call("glUniform1fARB"),
    DllFunc::call("glUniform2fARB"), DllFunc::call("glUniform3fARB"),
    DllFunc::call("glUniform4fARB"), DllFunc::call("glUniform1iARB"),
    DllFunc::call("glUniform2iARB"), DllFunc::call("glUniform3iARB"),
    DllFunc::call("glUniform4iARB"), DllFunc::call("glUniform1fvARB"),
    DllFunc::call("glUniform2fvARB"), DllFunc::call("glUniform3fvARB"),
    DllFunc::call("glUniform4fvARB"), DllFunc::call("glUniform1ivARB"),
    DllFunc::call("glUniform2ivARB"), DllFunc::call("glUniform3ivARB"),
    DllFunc::call("glUniform4ivARB"), DllFunc::call("glUniformMatrix2fvARB"),
    DllFunc::call("glUniformMatrix3fvARB"), DllFunc::call("glUniformMatrix4fvARB"),
    DllFunc::call("glGetObjectParameterfvARB"), DllFunc::call("glGetObjectParameterivARB"),
    DllFunc::call("glGetInfoLogARB"), DllFunc::call("glGetAttachedObjectsARB"),
    DllFunc::call("glGetUniformLocationARB"), DllFunc::call("glGetActiveUniformARB"),
    DllFunc::call("glGetUniformfvARB"), DllFunc::call("glGetUniformivARB"),
    DllFunc::call("glGetShaderSourceARB"), DllFunc::call("glVertexAttribPointerARB"),
    DllFunc::call("glEnableVertexAttribArrayARB"), DllFunc::call("glDisableVertexAttribArrayARB"),
    DllFunc::call("glBindAttribLocationARB"), DllFunc::call("glGetActiveAttribARB"),
    DllFunc::call("glGetAttribLocationARB")];
pub const VERTEX_SHADER_FUNCS: &[DllFunc] = &[
    DllFunc::call("glVertexAttribPointerARB"), DllFunc::call("glEnableVertexAttribArrayARB"),
    DllFunc::call("glDisableVertexAttribArrayARB"), DllFunc::call("glBindAttribLocationARB"),
    DllFunc::call("glGetActiveAttribARB"), DllFunc::call("glGetAttribLocationARB")];
pub const VBO_FUNCS: &[DllFunc] = &[
    DllFunc::call("glBindBufferARB"), DllFunc::call("glDeleteBuffersARB"),
    DllFunc::call("glGenBuffersARB"), DllFunc::call("glIsBufferARB"),
    DllFunc::call("glMapBufferARB"), DllFunc::call("glUnmapBufferARB"),
    DllFunc::call("glBufferDataARB"), DllFunc::call("glBufferSubDataARB")];
pub const OCCLUSION_FUNCS: &[DllFunc] = &[
    DllFunc::call("glGenQueriesARB"), DllFunc::call("glDeleteQueriesARB"),
    DllFunc::call("glIsQueryARB"), DllFunc::call("glBeginQueryARB"),
    DllFunc::call("glEndQueryARB"), DllFunc::call("glGetQueryivARB"),
    DllFunc::call("glGetQueryObjectivARB"), DllFunc::call("glGetQueryObjectuivARB")];
pub const TEXTURE_COMPRESSION_FUNCS: &[DllFunc] = &[
    DllFunc::call("glCompressedTexImage3DARB"), DllFunc::call("glCompressedTexImage2DARB"),
    DllFunc::call("glCompressedTexImage1DARB"), DllFunc::call("glCompressedTexSubImage3DARB"),
    DllFunc::call("glCompressedTexSubImage2DARB"), DllFunc::call("glCompressedTexSubImage1DARB"),
    DllFunc::call_ex("glGetCompressedTexImageARB", "glGetCompressedTexImage")];

// ---- Трейты бэкендов ----
// Реальные адаптеры: RealSdlGlBackend / RealGlBackend (ниже). Дефолты —
// нейтральные: no-op там, где C идёт в SDL/GL, 0/None/Err("") там, где
// C ждёт значение/NULL/-1 (как NULL-окно/host в C); пустая Err-строка —
// чтобы вызывающий код (`r_init_open_gl`) сам добрался до SDL_GetError.
// Статлесс-методы get_error/current_display_mode/bits_per_pixel в
// дефолтах — реальный SDL2 FFI / чистая формула (стиль W3-B079).
pub trait SdlGlBackend {
    /// `SDL_SetHint(name, value)` (результат-hint в C не проверяется).
    fn set_hint(&mut self, _name: &str, _value: &str) {}
    /// `SDL_GL_ResetAttributes()`
    fn reset_attributes(&mut self) {}
    /// `SDL_GL_SetAttribute(attr, value)` (ошибка в C не проверяется)
    fn set_attribute(&mut self, _attr: SdlGlAttr, _value: i32) {}
    /// `SDL_GL_GetAttribute(attr, &v)`; 0 = не выставлен/не поддержан.
    fn get_attribute(&self, _attr: SdlGlAttr) -> i32 { 0 }
    /// `SDL_GL_GetProcAddress(name)`; None = NULL.
    fn gl_get_proc_address(&self, _name: &str) -> Option<usize> { None }
    /// `nanoGL_GetProcAddress(name)` (только сборка XASH_NANOGL); None = NULL.
    fn nano_gl_get_proc_address(&self, _name: &str) -> Option<usize> { None }
    /// `SDL_GL_LoadLibrary(path)`; Err("") = ошибка без текста (см. выше).
    fn load_library(&mut self, _path: Option<&str>) -> Result<(), String> { Err(String::new()) }
    /// `SDL_GL_UnloadLibrary()`
    fn unload_library(&mut self) {}
    /// `SDL_GL_CreateContext(window)`; None = NULL.
    fn create_context(&mut self, _window: usize) -> Option<usize> { None }
    /// `SDL_GL_DeleteContext(ctx)` (null-контекст SDL игнорирует).
    fn delete_context(&mut self, _context: usize) {}
    /// `SDL_GL_MakeCurrent(window, ctx)`; Err("") = ошибка без текста.
    fn make_current(&mut self, _window: usize, _context: usize) -> Result<(), String> { Err(String::new()) }
    /// `SDL_GL_SetSwapInterval(interval)`; Err("") = ошибка без текста.
    fn set_swap_interval(&mut self, _interval: i32) -> Result<(), String> { Err(String::new()) }
    /// `SDL_GetError()`
    fn get_error(&self) -> String { sdl_gl_ffi::get_error() }
    /// `SDL_GetCurrentDisplayMode(display, &mode)`; до init — default.
    fn current_display_mode(&self, display: usize) -> DisplayMode { sdl_gl_ffi::current_display_mode(display) }
    /// `SDL_BITSPERPIXEL(format)`
    fn bits_per_pixel(&self, format: u32) -> i32 { sdl_bits_per_pixel(format) }
    /// Сброс `pgl*`-слота в NULL (как в `GL_CheckExtension` C).
    fn clear_function_slot(&mut self, _slot: &str) {}
    /// Запись адреса в `pgl*`-слот.
    fn set_function_slot(&mut self, _slot: &str, _addr: Option<usize>) {}
    /// Чтение `pgl*`-слота; None = NULL/не резолвился.
    fn function_slot(&self, _slot: &str) -> Option<usize> { None }
}
pub trait GlBackend {
    /// `glGetIntegerv(pname, out)`; нейтрально — `*out = 0`.
    fn get_integerv(&mut self, _pname: GlPname, out: &mut i32) { *out = 0; }
    /// `glGetFloatv(pname, out)`; нейтрально — `*out = 0.0`.
    fn get_floatv(&mut self, _pname: GlPname, out: &mut f32) { *out = 0.0; }
    /// `glGetString(name)`; None = NULL (нет контекста/расширения).
    fn get_string(&self, _name: GlStringName) -> Option<String> { None }
    /// `pglDebugMessageCallbackARB(GL_DebugOutput, NULL)`
    fn debug_message_callback(&mut self) {}
    /// `pglEnable(GL_DEBUG_OUTPUT_SYNCHRONOUS_ARB)`
    fn enable_debug_synchronous(&mut self) {}
    /// `pglDebugMessageControlARB(DONT_CARE, DONT_CARE, SEVERITY_LOW, 0, NULL, true)`
    fn debug_message_control_low(&mut self) {}
    fn get_integerv_value(&mut self, p: GlPname) -> i32 { let mut v = 0; self.get_integerv(p, &mut v); v }
    fn get_floatv_value(&mut self, p: GlPname) -> f32 { let mut v = 0.0; self.get_floatv(p, &mut v); v }
}
/// Движковый хост (`host.*`, cvar, `Sys_*`, `VID_*`): интеграционный
/// шов движка, реального C-хоста у standalone-порта нет — поэтому без
/// конкретного адаптера здесь, только нейтральные дефолты
/// (`0`/`false`/`None`/no-op, как нулевой `host` в C до иницита движка)
/// и [`FakeEngineHost`] для тестов. Интегратор пишет свой адаптер
/// поверх канонических engine-вызовов.
pub trait EngineHost {
    /// `host.developer`
    fn developer(&self) -> i32 { 0 }
    /// `Sys_CheckParm(name) != 0`
    fn check_parm(&self, _name: &str) -> bool { false }
    /// `Sys_GetParmFromCmdLine(name)`; None = параметра нет.
    fn parm_from_cmdline(&self, _name: &str) -> Option<String> { None }
    /// `host.hWnd` (`SDL_Window*` как usize); 0 = окна нет.
    fn window_handle(&self) -> usize { 0 }
    /// `Cvar_Get(name, default, scope, help)->integer`
    fn cvar_get_int(&mut self, _name: &str, _default: &str, _scope: &str, _help: &str) -> i32 { 0 }
    /// `cvar->integer` (0, если cvar нет)
    fn cvar_int(&self, _name: &str) -> i32 { 0 }
    /// `cvar->value` (0.0, если cvar нет)
    fn cvar_float(&self, _name: &str) -> f32 { 0.0 }
    /// `Cvar_Set(name, value)`
    fn cvar_set(&mut self, _name: &str, _value: &str) {}
    /// `Cvar_SetFloat(name, value)`
    fn cvar_set_float(&mut self, _name: &str, _value: f32) {}
    /// `Cvar_FullSet(name, value, CVAR_READ_ONLY|...)`
    fn cvar_full_set_readonly(&mut self, _name: &str, _value: &str) {}
    /// `cvar->modified` (или cvar отсутствует)
    fn cvar_is_modified(&self, _name: &str) -> bool { false }
    /// Сброс `cvar->modified`
    fn cvar_clear_modified(&mut self, _name: &str) {}
    /// `MsgDev(level, ...)`
    fn msg_dev(&mut self, _level: i32, _message: String) {}
    /// `Con_Printf/Msg(...)`
    fn msg(&mut self, _message: String) {}
    /// `VID_SetMode()`; false = не выставилось (как без окна в C).
    fn vid_set_mode(&mut self) -> bool { false }
    /// `VID_DestroyWindow()`
    fn vid_destroy_window(&mut self) {}
    /// `nanoGL_Init()` (только XASH_NANOGL-сборка)
    fn nano_gl_init(&mut self) {}
    /// `wes_init()` (только XASH_WES/REGAL-сборка)
    fn wes_init(&mut self) {}
    /// `Image_AddCmdFlags(flag)`
    fn add_image_flag(&mut self, _flag: &str) {}
}
/// Пустой бэкенд на нейтральных дефолтах трейтов (без SDL/GL/движка):
/// имя сохранено для совместимости API, паник больше не кидает.
#[derive(Debug, Default)]
pub struct TodoSdlGlBackend;
impl SdlGlBackend for TodoSdlGlBackend {}
#[derive(Debug, Default)]
pub struct TodoGlBackend;
impl GlBackend for TodoGlBackend {}
#[derive(Debug, Default)]
pub struct TodoEngineHost;
impl EngineHost for TodoEngineHost {}

// ---- РЕАЛЬНЫЙ SDL2 FFI (PLATFORM REALIZATION, без внешних крейтов) ----
// Подмножество C API из /usr/include/SDL2 (SDL 2.32), линк
// #[link(name = "SDL2")], стиль зеркалит W3-B079 (sdl2_ffi + адаптер
// с usize-хэндлами) и W3-B003 (dlopen/dlsym-резолв ARB-функций GL).
// Проверено ctypes-вызовом той же libSDL2 на этой машине: под
// dummy-видеодрайвером SDL_GL_LoadLibrary/SDL_GL_SetSwapInterval/
// SDL_GL_MakeCurrent(NULL) СЕГФОЛТЯТСЯ (у dummy нет GL-вtable),
// SDL_GL_GetAttribute возвращает -1; поэтому у адаптера гарды:
// load_library под dummy -> Err без вызова, swap/make_current без
// живого контекста -> Err("") без вызова (см. RealSdlGlBackend).
mod sdl_gl_ffi {
    use super::*;
    use std::ffi::{CStr, CString};
    use std::os::raw::{c_char, c_int, c_void};
    use std::ptr;

    /// Сырой `SDL_DisplayMode` SDL2 (`SDL_video.h`): порядок полей НЕ как
    /// у порт-[`DisplayMode`] (format первым, есть `driverdata`).
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct RawDisplayMode {
        format: u32,
        w: i32,
        h: i32,
        refresh_rate: i32,
        driverdata: *mut c_void,
    }
    impl Default for RawDisplayMode {
        fn default() -> Self {
            Self { format: 0, w: 0, h: 0, refresh_rate: 0, driverdata: ptr::null_mut() }
        }
    }
    impl From<RawDisplayMode> for DisplayMode {
        fn from(r: RawDisplayMode) -> Self {
            Self { w: r.w, h: r.h, format: r.format, refresh_rate: r.refresh_rate }
        }
    }

    #[link(name = "SDL2")]
    extern "C" {
        fn SDL_InitSubSystem(flags: u32) -> c_int;
        fn SDL_QuitSubSystem(flags: u32);
        fn SDL_WasInit(flags: u32) -> u32;
        fn SDL_GetCurrentVideoDriver() -> *const c_char;
        fn SDL_SetHint(name: *const c_char, value: *const c_char) -> c_int;
        fn SDL_GetError() -> *const c_char;
        fn SDL_GetCurrentDisplayMode(display_index: c_int, mode: *mut RawDisplayMode) -> c_int;
        fn SDL_GL_ResetAttributes();
        fn SDL_GL_SetAttribute(attr: c_int, value: c_int) -> c_int;
        fn SDL_GL_GetAttribute(attr: c_int, value: *mut c_int) -> c_int;
        fn SDL_GL_GetProcAddress(procname: *const c_char) -> *mut c_void;
        fn SDL_GL_LoadLibrary(path: *const c_char) -> c_int;
        fn SDL_GL_UnloadLibrary();
        fn SDL_GL_CreateContext(window: *mut c_void) -> *mut c_void;
        fn SDL_GL_DeleteContext(context: *mut c_void);
        fn SDL_GL_MakeCurrent(window: *mut c_void, context: *mut c_void) -> c_int;
        fn SDL_GL_SetSwapInterval(interval: c_int) -> c_int;
    }

    unsafe fn to_string(ptr_: *const c_char) -> String {
        if ptr_.is_null() { String::new() } else { CStr::from_ptr(ptr_).to_string_lossy().into_owned() }
    }
    fn handle(id: usize) -> *mut c_void { id as *mut c_void }
    fn c_str(s: &str) -> Option<CString> {
        // Как в C: строка обрезается первым NUL.
        let end = s.as_bytes().iter().position(|&b| b == 0).unwrap_or(s.len());
        CString::new(&s.as_bytes()[..end]).ok()
    }

    pub(super) fn video_ready() -> bool { unsafe { SDL_WasInit(SDL_INIT_VIDEO) & SDL_INIT_VIDEO != 0 } }
    pub(super) fn init_video() -> c_int { unsafe { SDL_InitSubSystem(SDL_INIT_VIDEO) } }
    pub(super) fn quit_video() { unsafe { SDL_QuitSubSystem(SDL_INIT_VIDEO) } }
    pub(super) fn current_video_driver() -> String { unsafe { to_string(SDL_GetCurrentVideoDriver()) } }
    pub(super) fn get_error() -> String { unsafe { to_string(SDL_GetError()) } }

    pub(super) fn set_hint(name: &str, value: &str) {
        if let (Some(n), Some(v)) = (c_str(name), c_str(value)) {
            unsafe { SDL_SetHint(n.as_ptr(), v.as_ptr()) };
        }
    }
    pub(super) fn reset_attributes() {
        if video_ready() { unsafe { SDL_GL_ResetAttributes() } }
    }
    pub(super) fn set_attribute(attr: SdlGlAttr, value: i32) {
        if video_ready() { unsafe { SDL_GL_SetAttribute(sdl_gl_attr_value(attr), value) }; }
    }
    pub(super) fn get_attribute(attr: SdlGlAttr) -> i32 {
        if !video_ready() { return 0; }
        let mut v: c_int = 0;
        if unsafe { SDL_GL_GetAttribute(sdl_gl_attr_value(attr), &mut v) } != 0 { 0 } else { v }
    }
    pub(super) fn gl_get_proc_address(name: &str) -> Option<usize> {
        if !video_ready() { return None; }
        let n = c_str(name)?;
        let p = unsafe { SDL_GL_GetProcAddress(n.as_ptr()) };
        if p.is_null() { None } else { Some(p as usize) }
    }
    pub(super) fn load_library(path: Option<&str>) -> Result<(), String> {
        if !video_ready() { return Err(String::new()); }
        // ctypes-проверено: dummy-драйвер сегфолтит в SDL_GL_LoadLibrary
        // (GL-вtable нет), на настоящем драйвере вызова нет причины боятся.
        if current_video_driver() == "dummy" {
            return Err("SDL_GL_LoadLibrary: dummy video driver has no GL".into());
        }
        let c_path = match path {
            Some(p) => Some(c_str(p).ok_or_else(|| "SDL_GL_LoadLibrary: bad path".to_string())?),
            None => None,
        };
        let ptr = c_path.as_ref().map_or(ptr::null(), |c| c.as_ptr());
        if unsafe { SDL_GL_LoadLibrary(ptr) } == 0 { Ok(()) } else { Err(get_error()) }
    }
    pub(super) fn unload_library() {
        // Под dummy проверено ctypes: безопасный no-op; без init не зовём.
        if video_ready() { unsafe { SDL_GL_UnloadLibrary() } }
    }
    pub(super) fn create_context(window: usize) -> Option<usize> {
        if window == 0 || !video_ready() { return None; }
        let p = unsafe { SDL_GL_CreateContext(handle(window)) };
        if p.is_null() { None } else { Some(p as usize) }
    }
    pub(super) fn delete_context(context: usize) {
        if context != 0 && video_ready() { unsafe { SDL_GL_DeleteContext(handle(context)) } }
    }
    pub(super) fn make_current(window: usize, context: usize) -> Result<(), String> {
        if window == 0 || context == 0 || !video_ready() { return Err(String::new()); }
        if unsafe { SDL_GL_MakeCurrent(handle(window), handle(context)) } == 0 {
            Ok(())
        } else {
            Err(get_error())
        }
    }
    pub(super) fn set_swap_interval(interval: i32) -> Result<(), String> {
        // Вызывающий адаптер гарантирует живой контекст: без него SDL
        // (dummy — сегфолт, настоящий — ошибка) звать нельзя.
        if unsafe { SDL_GL_SetSwapInterval(interval) } == 0 { Ok(()) } else { Err(get_error()) }
    }
    pub(super) fn current_display_mode(display: usize) -> DisplayMode {
        if !video_ready() { return DisplayMode::default(); }
        let display = display.min(i32::MAX as usize) as c_int;
        let mut m = RawDisplayMode::default();
        if unsafe { SDL_GetCurrentDisplayMode(display, &mut m) } != 0 { DisplayMode::default() } else { m.into() }
    }
}

/// Реальный SDL-GL адаптер [`SdlGlBackend`]: все методы — настоящий SDL2
/// FFI (статлесс `get_error`/`current_display_mode`/`bits_per_pixel`
/// наследуются из дефолтов трейта — там тот же FFI/формула).
/// Хэндлы окна/контекста — `SDL_Window*`/`SDL_GLContext` как `usize`
/// (0 = нет). Адаптер запоминает последний созданный/сделанный текущим
/// контекст: без него `set_swap_interval`/`make_current` не ходят в SDL
/// (ctypes-проверено: под dummy это сегфолт, по SDL-докам swap требует
/// current context) и возвращают `Err("")`, как нейтральный дефолт.
/// `nano_gl_get_proc_address`: на android — хост-символ nanoGL-загрузчика
/// (стиль W3-B075), везде ещё — None (символа в SDL/libGL нет).
/// `Drop` намеренно нет: выгрузка библиотеки/quit — явными
/// `unload_library`/`shutdown_video`, иначе закрылась бы подсистема,
/// поднятая приложением-интегратором снаружи.
#[derive(Debug, Default)]
pub struct RealSdlGlBackend {
    /// `pgl*`-слоты по имени слота (`DllFunc.slot`); None = NULL.
    slots: HashMap<String, Option<usize>>,
    /// Последний контекст, созданный/сделанный текущим этим адаптером.
    current_context: Option<usize>,
}

/// Алиас удобного имени для интегратора (стиль W3-B079).
pub type RealSdlGl = RealSdlGlBackend;

impl RealSdlGlBackend {
    pub fn new() -> Self { Self::default() }
    /// `SDL_InitSubSystem(SDL_INIT_VIDEO)`; `Err(SDL_GetError())` при фейле
    /// (headless без драйвера — штатный путь, не паника).
    pub fn init_video(&mut self) -> Result<(), String> {
        if sdl_gl_ffi::init_video() != 0 { Err(sdl_gl_ffi::get_error()) } else { Ok(()) }
    }
    /// `SDL_GL_UnloadLibrary()` + `SDL_QuitSubSystem(SDL_INIT_VIDEO)`,
    /// если подсистема поднята.
    pub fn shutdown_video(&mut self) {
        self.unload_library();
        self.current_context = None;
        if sdl_gl_ffi::video_ready() { sdl_gl_ffi::quit_video(); }
    }
    /// Поднята ли видео-подсистема (`SDL_WasInit(SDL_INIT_VIDEO)`).
    pub fn video_ready(&self) -> bool { sdl_gl_ffi::video_ready() }
    /// `SDL_GetCurrentVideoDriver()` (`""` до иницита).
    pub fn video_driver_name(&self) -> String { sdl_gl_ffi::current_video_driver() }
    /// Контекст, запомненный адаптером (0 = нет).
    pub fn current_context(&self) -> usize { self.current_context.unwrap_or(0) }
}

impl SdlGlBackend for RealSdlGlBackend {
    fn set_hint(&mut self, name: &str, value: &str) { sdl_gl_ffi::set_hint(name, value); }
    fn reset_attributes(&mut self) { sdl_gl_ffi::reset_attributes(); }
    fn set_attribute(&mut self, attr: SdlGlAttr, value: i32) { sdl_gl_ffi::set_attribute(attr, value); }
    fn get_attribute(&self, attr: SdlGlAttr) -> i32 { sdl_gl_ffi::get_attribute(attr) }
    fn gl_get_proc_address(&self, name: &str) -> Option<usize> { sdl_gl_ffi::gl_get_proc_address(name) }
    fn nano_gl_get_proc_address(&self, name: &str) -> Option<usize> {
        #[cfg(target_os = "android")]
        {
            // Хост-символ nanoGL-загрузчика (`<GL/nanogl.h>` в C-сборке
            // XASH_NANOGL; стиль W3-B075): в libSDL2/libGL его нет.
            extern "C" {
                fn nanoGL_GetProcAddress(name: *const std::ffi::c_char) -> *mut std::ffi::c_void;
            }
            let end = name.as_bytes().iter().position(|&b| b == 0).unwrap_or(name.len());
            let Ok(c) = std::ffi::CString::new(&name.as_bytes()[..end]) else { return None };
            let ptr = unsafe { nanoGL_GetProcAddress(c.as_ptr()) };
            if ptr.is_null() { None } else { Some(ptr as usize) }
        }
        #[cfg(not(target_os = "android"))]
        {
            let _ = name;
            None
        }
    }
    fn load_library(&mut self, path: Option<&str>) -> Result<(), String> { sdl_gl_ffi::load_library(path) }
    fn unload_library(&mut self) {
        sdl_gl_ffi::unload_library();
        self.current_context = None;
    }
    fn create_context(&mut self, window: usize) -> Option<usize> {
        let ctx = sdl_gl_ffi::create_context(window)?;
        // SDL_GL_CreateContext делает контекст текущим сам.
        self.current_context = Some(ctx);
        Some(ctx)
    }
    fn delete_context(&mut self, context: usize) {
        sdl_gl_ffi::delete_context(context);
        if self.current_context == Some(context) { self.current_context = None; }
    }
    fn make_current(&mut self, window: usize, context: usize) -> Result<(), String> {
        let r = sdl_gl_ffi::make_current(window, context)?;
        self.current_context = Some(context);
        Ok(r)
    }
    fn set_swap_interval(&mut self, interval: i32) -> Result<(), String> {
        if self.current_context.is_none() { return Err(String::new()); }
        sdl_gl_ffi::set_swap_interval(interval)
    }
    fn clear_function_slot(&mut self, slot: &str) { self.slots.insert(slot.to_string(), None); }
    fn set_function_slot(&mut self, slot: &str, addr: Option<usize>) { self.slots.insert(slot.to_string(), addr); }
    fn function_slot(&self, slot: &str) -> Option<usize> { self.slots.get(slot).copied().flatten() }
}

// ---- РЕАЛЬНЫЙ GL FFI (PLATFORM REALIZATION, стиль W3-B003) ----
// Core-подмножество линкуется напрямую в libGL (`#[link(name = "GL")]`),
// ARB debug-output резолвится dlsym из libGL.so.1 (как SGIS в B003:
// хэндл/символы — OnceLock-кэш; null = метод no-op без паники).
// Контекст адаптер не создаёт: вызовы идут в текущий контекст
// интегратора; без контекста методы в тестах не дёргаются.

use std::ffi::{c_char, c_void};
use std::ptr;
use std::sync::OnceLock;

#[link(name = "GL")]
extern "C" {
    fn glGetIntegerv(pname: u32, params: *mut i32);
    fn glGetFloatv(pname: u32, params: *mut f32);
    fn glGetString(name: u32) -> *const c_char;
    fn glEnable(cap: u32);
}

// glibc >= 2.34: dlopen/dlsym живут в libc, отдельный -ldl не нужен.
extern "C" {
    fn dlopen(filename: *const c_char, flag: i32) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}

const RTLD_NOW: i32 = 2;
const RTLD_GLOBAL: i32 = 0x00100;

/// Хэндл libGL.so.1: dlopen один раз на процесс (не закрывается — живёт
/// весь процесс, как `pgl*` в C); null хранится как 0.
static LIBGL_HANDLE: OnceLock<usize> = OnceLock::new();

fn libgl_handle() -> *mut c_void {
    *LIBGL_HANDLE.get_or_init(|| unsafe {
        dlopen(b"libGL.so.1\0".as_ptr().cast(), RTLD_NOW | RTLD_GLOBAL) as usize
    }) as *mut c_void
}

/// Резолв символа из libGL.so.1 через dlopen/dlsym; `name` — NUL-terminated.
pub fn resolve_gl_symbol(name: &'static [u8]) -> *mut c_void {
    unsafe {
        let handle = libgl_handle();
        if handle.is_null() { return ptr::null_mut(); }
        dlsym(handle, name.as_ptr().cast())
    }
}

/// Маппинг [`GlPname`] в числовой `pname` для `glGetIntegerv/Floatv`
/// (значения сверены с /usr/include/GL/glext.h + glcorearb.h).
pub fn gl_pname_value(pname: GlPname) -> u32 {
    match pname {
        GlPname::MaxTextureUnitsArb => 0x84E2,          // GL_MAX_TEXTURE_UNITS_ARB
        GlPname::MaxTextureCoordsArb => 0x8871,         // GL_MAX_TEXTURE_COORDS_ARB
        GlPname::MaxTexImageUnitsArb => 0x8872,         // GL_MAX_TEXTURE_IMAGE_UNITS_ARB
        GlPname::MaxCubeMapTextureSizeArb => 0x851C,    // GL_MAX_CUBE_MAP_TEXTURE_SIZE_ARB
        GlPname::Max3dTextureSize => 0x8073,            // GL_MAX_3D_TEXTURE_SIZE
        GlPname::MaxTextureSize => 0x0D33,              // GL_MAX_TEXTURE_SIZE
        GlPname::MaxRectangleTextureSizeNv => 0x84F8,   // GL_MAX_RECTANGLE_TEXTURE_SIZE_NV
        GlPname::MaxRectangleTextureSizeExt => 0x84F8,  // GL_MAX_RECTANGLE_TEXTURE_SIZE_EXT (core-имя то же значение)
        GlPname::MaxTextureMaxAnisotropyExt => 0x84FF,  // GL_MAX_TEXTURE_MAX_ANISOTROPY_EXT
        GlPname::MaxTextureLodBiasExt => 0x84FD,        // GL_MAX_TEXTURE_LOD_BIAS_EXT
        GlPname::MaxVertexUniformComponentsArb => 0x8B4A, // GL_MAX_VERTEX_UNIFORM_COMPONENTS_ARB
        GlPname::MaxVertexAttribsArb => 0x8869,         // GL_MAX_VERTEX_ATTRIBS_ARB
    }
}

/// Маппинг [`GlStringName`] в числовой `name` для `glGetString`.
pub fn gl_string_name_value(name: GlStringName) -> u32 {
    match name {
        GlStringName::Vendor => 0x1F00,     // GL_VENDOR
        GlStringName::Renderer => 0x1F01,   // GL_RENDERER
        GlStringName::Version => 0x1F02,    // GL_VERSION
        GlStringName::Extensions => 0x1F03, // GL_EXTENSIONS
    }
}

/// Сигнатура `GLDEBUGPROC` (ARB_debug_output): `APIENTRY` на Linux = cdecl.
type GlDebugProc = unsafe extern "C" fn(u32, u32, u32, u32, i32, *const c_char, *mut c_void);
type DebugMessageCallbackFn = unsafe extern "C" fn(Option<GlDebugProc>, *mut c_void);
type DebugMessageControlFn = unsafe extern "C" fn(u32, u32, u32, i32, *const c_char, u8);

static DEBUG_CALLBACK_FN: OnceLock<Option<DebugMessageCallbackFn>> = OnceLock::new();
static DEBUG_CONTROL_FN: OnceLock<Option<DebugMessageControlFn>> = OnceLock::new();

fn resolve_debug_message_callback() -> Option<DebugMessageCallbackFn> {
    *DEBUG_CALLBACK_FN.get_or_init(|| {
        let p = resolve_gl_symbol(b"glDebugMessageCallbackARB\0");
        if p.is_null() { None } else { Some(unsafe { std::mem::transmute::<*mut c_void, DebugMessageCallbackFn>(p) }) }
    })
}
fn resolve_debug_message_control() -> Option<DebugMessageControlFn> {
    *DEBUG_CONTROL_FN.get_or_init(|| {
        let p = resolve_gl_symbol(b"glDebugMessageControlARB\0");
        if p.is_null() { None } else { Some(unsafe { std::mem::transmute::<*mut c_void, DebugMessageControlFn>(p) }) }
    })
}

/// Состояние реального callback'а: GL зовёт extern "C" fn без замыканий,
/// поэтому developer-порог и накопленные строки живут в thread_local
/// (как глобальные `host.developer`/`Con_Printf` в C); интегратор
/// забирает строки через [`RealGlBackend::take_debug_messages`].
#[derive(Default)]
struct DebugCallbackState {
    developer: i32,
    messages: Vec<String>,
}
thread_local! {
    static DEBUG_CALLBACK_STATE: std::cell::RefCell<DebugCallbackState> =
        const { std::cell::RefCell::new(DebugCallbackState { developer: 0, messages: Vec::new() }) };
}

/// Реальный `GL_DebugOutput`-callback оригинала: пороги/формат —
/// чистая [`gl_debug_output`], вывод — накопление в thread_local
/// (интегратор зеркалит в `Con_Printf`). `length >= 0` — сообщение
/// не обязано быть NUL-terminated, читаем ровно `length` байт.
unsafe extern "C" fn gl_debug_output_callback(
    _source: u32, typ: u32, _id: u32, _severity: u32,
    length: i32, message: *const c_char, _user_param: *mut c_void,
) {
    if message.is_null() { return; }
    let text = if length >= 0 {
        let bytes = unsafe { std::slice::from_raw_parts(message.cast::<u8>(), length as usize) };
        String::from_utf8_lossy(bytes).into_owned()
    } else {
        unsafe { std::ffi::CStr::from_ptr(message) }.to_string_lossy().into_owned()
    };
    let _ = DEBUG_CALLBACK_STATE.try_with(|state| {
        let mut state = state.borrow_mut();
        if let Some(line) = gl_debug_output(state.developer, typ, &text) {
            state.messages.push(line);
        }
    });
}

/// Реальный GL-бэкенд [`GlBackend`]: `glGetIntegerv/Floatv/String` и
/// `glEnable` — прямой вызов в libGL (текущий контекст создал
/// интегратор, как `pgl*` в C после `GL_CreateContext`), ARB
/// debug-output — dlsym-резолв при конструировании: если символа нет,
/// debug-методы — no-op без паники, доступность —
/// `has_debug_message_callback()`/`has_debug_message_control()`.
/// Сообщения установленного callback'а копятся в thread_local и
/// забираются [`Self::take_debug_messages`].
#[derive(Debug)]
pub struct RealGlBackend {
    debug_callback_fn: Option<DebugMessageCallbackFn>,
    debug_control_fn: Option<DebugMessageControlFn>,
    /// `host.developer` для callback-порогов (синкается в thread_local
    /// при установке callback'а и в [`Self::set_debug_developer`]).
    pub debug_developer: i32,
    debug_callback_installed: bool,
    debug_sync_enabled: bool,
    debug_control_low_called: bool,
}

impl RealGlBackend {
    pub fn new() -> Self {
        Self {
            debug_callback_fn: resolve_debug_message_callback(),
            debug_control_fn: resolve_debug_message_control(),
            debug_developer: 0,
            debug_callback_installed: false,
            debug_sync_enabled: false,
            debug_control_low_called: false,
        }
    }
    pub fn has_debug_message_callback(&self) -> bool { self.debug_callback_fn.is_some() }
    pub fn has_debug_message_control(&self) -> bool { self.debug_control_fn.is_some() }
    pub fn debug_callback_installed(&self) -> bool { self.debug_callback_installed }
    pub fn debug_sync_enabled(&self) -> bool { self.debug_sync_enabled }
    pub fn debug_control_low_called(&self) -> bool { self.debug_control_low_called }
    /// Задать `host.developer` для callback-порогов (как поле хоста в C).
    pub fn set_debug_developer(&mut self, developer: i32) {
        self.debug_developer = developer;
        let _ = DEBUG_CALLBACK_STATE.try_with(|s| s.borrow_mut().developer = developer);
    }
    /// Забрать накопленные callback-сообщения (C: `Con_Printf` на месте).
    pub fn take_debug_messages(&mut self) -> Vec<String> {
        DEBUG_CALLBACK_STATE.try_with(|s| std::mem::take(&mut s.borrow_mut().messages)).unwrap_or_default()
    }
}

impl Default for RealGlBackend {
    fn default() -> Self { Self::new() }
}

impl GlBackend for RealGlBackend {
    fn get_integerv(&mut self, pname: GlPname, out: &mut i32) {
        let mut v: i32 = 0;
        unsafe { glGetIntegerv(gl_pname_value(pname), &mut v) };
        *out = v;
    }
    fn get_floatv(&mut self, pname: GlPname, out: &mut f32) {
        let mut v: f32 = 0.0;
        unsafe { glGetFloatv(gl_pname_value(pname), &mut v) };
        *out = v;
    }
    fn get_string(&self, name: GlStringName) -> Option<String> {
        let p = unsafe { glGetString(gl_string_name_value(name)) };
        if p.is_null() {
            None
        } else {
            Some(unsafe { std::ffi::CStr::from_ptr(p) }.to_string_lossy().into_owned())
        }
    }
    fn debug_message_callback(&mut self) {
        // NEEDS load_proc: если glDebugMessageCallbackARB отсутствует
        // в libGL (dlsym дал null), интегратору нужен load_proc —
        // SDL_GL_GetProcAddress, как pgl* в gl_dynamic.h. До тех пор
        // метод — no-op, доступность — has_debug_message_callback().
        self.set_debug_developer(self.debug_developer);
        if let Some(f) = self.debug_callback_fn {
            unsafe { f(Some(gl_debug_output_callback), ptr::null_mut()) };
            self.debug_callback_installed = true;
        }
    }
    fn enable_debug_synchronous(&mut self) {
        unsafe { glEnable(GL_DEBUG_OUTPUT_SYNCHRONOUS_ARB_VALUE) };
        self.debug_sync_enabled = true;
    }
    fn debug_message_control_low(&mut self) {
        // C: pglDebugMessageControlARB(GL_DONT_CARE, GL_DONT_CARE,
        // GL_DEBUG_SEVERITY_LOW_ARB, 0, NULL, GL_TRUE)
        if let Some(f) = self.debug_control_fn {
            unsafe {
                f(GL_DONT_CARE_VALUE, GL_DONT_CARE_VALUE, GL_DEBUG_SEVERITY_LOW_ARB_VALUE, 0, ptr::null(), 1)
            };
            self.debug_control_low_called = true;
        }
    }
}

/// Алиас удобного имени для интегратора (стиль W3-B003).
pub type RealGl = RealGlBackend;

// ---- Фейки (реальные, для тестов) ----
#[derive(Debug, Default)]
pub struct FakeSdlGlBackend {
    pub hints: Vec<(String, String)>,
    pub attr_log: Vec<(SdlGlAttr, i32)>,
    pub attrs: HashMap<SdlGlAttr, i32>,
    pub resets: usize,
    pub display_mode: DisplayMode,
    pub bpp: i32,
    pub error: String,
    pub proc_missing: HashSet<String>,
    pub proc_addrs: HashMap<String, usize>,
    pub slots: HashMap<String, Option<usize>>,
    pub create_ok: bool,
    pub next_context: usize,
    pub deleted: Vec<usize>,
    pub make_current_ok: bool,
    pub make_current_calls: Vec<(usize, usize)>,
    pub swap_ok: bool,
    pub swap_intervals: Vec<i32>,
    pub load_ok: bool,
    pub loaded: Vec<Option<String>>,
    pub unload_count: usize,
}
impl FakeSdlGlBackend {
    pub fn new() -> Self { Self { create_ok: true, next_context: 0xC070, make_current_ok: true, swap_ok: true, load_ok: true, bpp: 32, ..Default::default() } }
}
impl SdlGlBackend for FakeSdlGlBackend {
    fn set_hint(&mut self, n: &str, v: &str) { self.hints.push((n.into(), v.into())); }
    fn reset_attributes(&mut self) { self.resets += 1; self.attrs.clear(); }
    fn set_attribute(&mut self, a: SdlGlAttr, v: i32) { self.attr_log.push((a, v)); self.attrs.insert(a, v); }
    fn get_attribute(&self, a: SdlGlAttr) -> i32 { self.attrs.get(&a).copied().unwrap_or(0) }
    fn gl_get_proc_address(&self, n: &str) -> Option<usize> {
        if self.proc_missing.contains(n) { None } else { Some(*self.proc_addrs.get(n).unwrap_or(&0x1000)) }
    }
    fn nano_gl_get_proc_address(&self, n: &str) -> Option<usize> { self.gl_get_proc_address(n) }
    fn load_library(&mut self, p: Option<&str>) -> Result<(), String> {
        self.loaded.push(p.map(|s| s.to_string()));
        if self.load_ok { Ok(()) } else { Err(self.error.clone()) }
    }
    fn unload_library(&mut self) { self.unload_count += 1; }
    fn create_context(&mut self, _w: usize) -> Option<usize> { if self.create_ok { Some(self.next_context) } else { None } }
    fn delete_context(&mut self, c: usize) { self.deleted.push(c); self.slot_clear_ctx(c); }
    fn make_current(&mut self, w: usize, c: usize) -> Result<(), String> {
        self.make_current_calls.push((w, c));
        if self.make_current_ok { Ok(()) } else { Err(self.error.clone()) }
    }
    fn set_swap_interval(&mut self, i: i32) -> Result<(), String> {
        self.swap_intervals.push(i);
        if self.swap_ok { Ok(()) } else { Err(self.error.clone()) }
    }
    fn get_error(&self) -> String { self.error.clone() }
    fn current_display_mode(&self, _d: usize) -> DisplayMode { self.display_mode }
    fn bits_per_pixel(&self, _f: u32) -> i32 { self.bpp }
    fn clear_function_slot(&mut self, s: &str) { self.slots.insert(s.into(), None); }
    fn set_function_slot(&mut self, s: &str, a: Option<usize>) { self.slots.insert(s.into(), a); }
    fn function_slot(&self, s: &str) -> Option<usize> { self.slots.get(s).copied().flatten() }
}
impl FakeSdlGlBackend { fn slot_clear_ctx(&mut self, _c: usize) {} }

#[derive(Debug, Default)]
pub struct FakeGlBackend {
    pub integers: HashMap<GlPname, i32>,
    pub floats: HashMap<GlPname, f32>,
    pub strings: HashMap<GlStringName, String>,
    pub debug_callback: bool,
    pub debug_sync: bool,
    pub debug_control_low: bool,
}
impl GlBackend for FakeGlBackend {
    fn get_integerv(&mut self, p: GlPname, o: &mut i32) {
        *o = self.integers.get(&p).copied().unwrap_or(match p {
            GlPname::MaxTextureUnitsArb | GlPname::MaxTextureCoordsArb | GlPname::MaxTexImageUnitsArb => 4,
            GlPname::Max3dTextureSize => 64,
            GlPname::MaxCubeMapTextureSizeArb => 1024,
            GlPname::MaxTextureSize => 2048,
            GlPname::MaxRectangleTextureSizeNv | GlPname::MaxRectangleTextureSizeExt => 4096,
            GlPname::MaxVertexUniformComponentsArb => 1024,
            GlPname::MaxVertexAttribsArb => 16,
            _ => 0,
        });
    }
    fn get_floatv(&mut self, p: GlPname, o: &mut f32) {
        *o = self.floats.get(&p).copied().unwrap_or(match p {
            GlPname::MaxTextureMaxAnisotropyExt => 16.0,
            GlPname::MaxTextureLodBiasExt => 2.0,
            _ => 0.0,
        });
    }
    fn get_string(&self, n: GlStringName) -> Option<String> { Some(self.strings.get(&n).cloned().unwrap_or_default()) }
    fn debug_message_callback(&mut self) { self.debug_callback = true; }
    fn enable_debug_synchronous(&mut self) { self.debug_sync = true; }
    fn debug_message_control_low(&mut self) { self.debug_control_low = true; }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CvarState { pub integer: i32, pub value: f32, pub modified: bool }
#[derive(Debug, Default)]
pub struct FakeEngineHost {
    pub developer_level: i32,
    pub parms: HashSet<String>,
    pub parm_values: HashMap<String, String>,
    pub cvars: HashMap<String, CvarState>,
    pub logs: Vec<(i32, String)>,
    pub msgs: Vec<String>,
    pub window: usize,
    pub vid_set_mode_result: bool,
    pub vid_destroy_count: usize,
    pub nano_init_count: usize,
    pub wes_init_count: usize,
    pub image_flags: Vec<String>,
    pub full_set: Vec<(String, String)>,
}
impl FakeEngineHost {
    pub fn new() -> Self { Self { vid_set_mode_result: true, window: 0xAA, ..Default::default() } }
    pub fn set_cvar(&mut self, n: &str, i: i32, v: f32) { self.cvars.insert(n.into(), CvarState { integer: i, value: v, modified: false }); }
}
impl EngineHost for FakeEngineHost {
    fn developer(&self) -> i32 { self.developer_level }
    fn check_parm(&self, n: &str) -> bool { self.parms.contains(n) }
    fn parm_from_cmdline(&self, n: &str) -> Option<String> { self.parm_values.get(n).cloned().or_else(|| self.parms.contains(n).then(|| "1".to_string())) }
    fn window_handle(&self) -> usize { self.window }
    fn cvar_get_int(&mut self, n: &str, d: &str, _s: &str, _h: &str) -> i32 {
        let e = self.cvars.entry(n.to_string()).or_insert(CvarState { integer: atoi_c(d), value: atoi_c(d) as f32, modified: false });
        e.integer
    }
    fn cvar_int(&self, n: &str) -> i32 { self.cvars.get(n).map(|c| c.integer).unwrap_or(0) }
    fn cvar_float(&self, n: &str) -> f32 { self.cvars.get(n).map(|c| c.value).unwrap_or(0.0) }
    fn cvar_set(&mut self, n: &str, v: &str) {
        let i = atoi_c(v);
        let f = v.parse::<f32>().unwrap_or(i as f32);
        self.cvars.insert(n.into(), CvarState { integer: i, value: f, modified: true });
    }
    fn cvar_set_float(&mut self, n: &str, v: f32) { self.cvar_set(n, &format!("{v}")); }
    fn cvar_full_set_readonly(&mut self, n: &str, v: &str) { self.full_set.push((n.into(), v.into())); self.cvar_set(n, v); }
    fn cvar_is_modified(&self, n: &str) -> bool { self.cvars.get(n).map(|c| c.modified).unwrap_or(false) }
    fn cvar_clear_modified(&mut self, n: &str) { if let Some(c) = self.cvars.get_mut(n) { c.modified = false; } }
    fn msg_dev(&mut self, l: i32, m: String) { self.logs.push((l, m)); }
    fn msg(&mut self, m: String) { self.msgs.push(m); }
    fn vid_set_mode(&mut self) -> bool { self.vid_set_mode_result }
    fn vid_destroy_window(&mut self) { self.vid_destroy_count += 1; }
    fn nano_gl_init(&mut self) { self.nano_init_count += 1; }
    fn wes_init(&mut self) { self.wes_init_count += 1; }
    fn add_image_flag(&mut self, f: &str) { self.image_flags.push(f.into()); }
}

// ---- GL_DebugOutput (чистая часть) ----
/// Формат+порог оригинала: `None` = молчит при данном `developer`.
pub fn gl_debug_output(developer: i32, typ: u32, message: &str) -> Option<String> {
    match typ {
        GL_DEBUG_TYPE_ERROR_ARB_VALUE if developer < D_ERROR => None,
        GL_DEBUG_TYPE_ERROR_ARB_VALUE => Some(format!("^1OpenGL Error:^7 {message}\n")),
        GL_DEBUG_TYPE_DEPRECATED_BEHAVIOR_ARB_VALUE | GL_DEBUG_TYPE_UNDEFINED_BEHAVIOR_ARB_VALUE if developer < D_WARN => None,
        t if t == GL_DEBUG_TYPE_DEPRECATED_BEHAVIOR_ARB_VALUE || t == GL_DEBUG_TYPE_UNDEFINED_BEHAVIOR_ARB_VALUE => {
            Some(format!("^3OpenGL Warning:^7 {message}\n"))
        }
        GL_DEBUG_TYPE_PORTABILITY_ARB_VALUE if developer < D_NOTE => None,
        GL_DEBUG_TYPE_PORTABILITY_ARB_VALUE => Some(format!("^3OpenGL Warning:^7 {message}\n")),
        GL_DEBUG_TYPE_PERFORMANCE_ARB_VALUE if developer < D_NOTE => None,
        GL_DEBUG_TYPE_PERFORMANCE_ARB_VALUE => Some(format!("OpenGL Notify: {message}\n")),
        _ if developer <= D_NOTE => None,
        _ => Some(format!("OpenGL: {message}\n")),
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcAddressKind { Sdl, NanoGl }
pub fn gl_get_proc_address<S: SdlGlBackend, H: EngineHost>(sdl: &S, host: &mut H, kind: ProcAddressKind, name: &str) -> Option<usize> {
    let f = match kind {
        ProcAddressKind::Sdl => sdl.gl_get_proc_address(name),
        ProcAddressKind::NanoGl => sdl.nano_gl_get_proc_address(name),
    };
    if f.is_none() { host.msg_dev(D_ERROR, format!("Error: GL_GetProcAddress failed for {name}\n")); }
    f
}

// ---- GL_UpdateSwapInterval ----
pub fn gl_update_swap_interval<S: SdlGlBackend, H: EngineHost>(sdl: &mut S, host: &mut H) {
    if host.cvar_is_modified("gl_swapInterval") {
        host.cvar_clear_modified("gl_swapInterval");
        if sdl.set_swap_interval(host.cvar_int("gl_swapInterval")).is_err() {
            host.msg_dev(D_ERROR, format!("SDL_GL_SetSwapInterval: {}\n", sdl.get_error()));
        }
    }
}

// ---- GL_SetupAttributes: чистый план + исполнение ----
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ProfileFlags { pub windows: bool, pub gles: bool, pub nanogl: bool, pub wes_or_regal: bool, pub gl_static: bool }
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SetupEvent {
    Hint(String, String), ResetAttributes, Attr(SdlGlAttr, i32),
    MsgDev(i32, String), Msg(String),
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetupPlan { pub events: Vec<SetupEvent>, pub extended: bool, pub final_safe: i32 }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SetupAttributesParams {
    pub safe: i32, pub desktop_bits_pixel: i32, pub stencil_bits: i32,
    pub msaa: i32, pub profile: ProfileFlags, pub gldebug_active: bool,
}
pub fn gl_setup_attributes_plan(p: &SetupAttributesParams) -> SetupPlan {
    let mut ev = Vec::new();
    let mut extended = false;
    if !p.profile.windows {
        ev.push(SetupEvent::Hint("SDL_VIDEO_X11_XRANDR".into(), "1".into()));
        ev.push(SetupEvent::Hint("SDL_VIDEO_X11_XVIDMODE".into(), "1".into()));
        ev.push(SetupEvent::Hint("SDL_QTWAYLAND_CONTENT_ORIENTATION".into(), "landscape".into()));
    }
    ev.push(SetupEvent::ResetAttributes);
    if p.profile.gles {
        ev.push(SetupEvent::Attr(SdlGlAttr::ContextProfileMask, SDL_GL_CONTEXT_PROFILE_ES));
        ev.push(SetupEvent::Attr(SdlGlAttr::ContextEgl, 1));
        if p.profile.nanogl {
            ev.push(SetupEvent::Attr(SdlGlAttr::ContextMajorVersion, 1));
            ev.push(SetupEvent::Attr(SdlGlAttr::ContextMinorVersion, 1));
        } else if p.profile.wes_or_regal {
            ev.push(SetupEvent::Attr(SdlGlAttr::ContextMajorVersion, 2));
            ev.push(SetupEvent::Attr(SdlGlAttr::ContextMinorVersion, 0));
        }
    } else if !p.profile.gl_static && p.gldebug_active {
        ev.push(SetupEvent::MsgDev(D_NOTE, "Creating an extended GL context for debug...\n".into()));
        ev.push(SetupEvent::Attr(SdlGlAttr::ContextFlags, SDL_GL_CONTEXT_DEBUG_FLAG));
        extended = true;
    }
    ev.push(SetupEvent::Attr(SdlGlAttr::DoubleBuffer, 1));
    if p.safe > SAFE_DONTCARE {
        return SetupPlan { events: ev, extended, final_safe: -1 };
    }
    if p.safe > SAFE_NO {
        ev.push(SetupEvent::Msg(format!("Trying safe opengl mode {}\n", p.safe)));
    }
    if p.safe >= SAFE_NOACC {
        ev.push(SetupEvent::Attr(SdlGlAttr::AcceleratedVisual, 1));
    }
    ev.push(SetupEvent::Msg(format!("bpp {}\n", p.desktop_bits_pixel)));
    if p.safe < SAFE_NODEPTH {
        ev.push(SetupEvent::Attr(SdlGlAttr::DepthSize, 24));
    } else if p.safe < 5 {
        ev.push(SetupEvent::Attr(SdlGlAttr::DepthSize, 8));
    }
    if p.safe < SAFE_NOATTRIB {
        if p.desktop_bits_pixel >= 24 {
            if p.desktop_bits_pixel == 32 { ev.push(SetupEvent::Attr(SdlGlAttr::AlphaSize, 8)); }
            ev.push(SetupEvent::Attr(SdlGlAttr::RedSize, 8));
            ev.push(SetupEvent::Attr(SdlGlAttr::GreenSize, 8));
            ev.push(SetupEvent::Attr(SdlGlAttr::BlueSize, 8));
        } else {
            ev.push(SetupEvent::Attr(SdlGlAttr::RedSize, 5));
            ev.push(SetupEvent::Attr(SdlGlAttr::GreenSize, 6));
            ev.push(SetupEvent::Attr(SdlGlAttr::BlueSize, 5));
        }
    }
    if p.safe >= SAFE_DONTCARE {
        return SetupPlan { events: ev, extended, final_safe: p.safe };
    }
    ev.push(SetupEvent::Attr(SdlGlAttr::StencilSize, p.stencil_bits));
    let samples = match p.msaa { 2 | 4 | 8 | 16 => p.msaa, _ => 0 };
    if samples != 0 {
        ev.push(SetupEvent::Attr(SdlGlAttr::MultisampleBuffers, 1));
        ev.push(SetupEvent::Attr(SdlGlAttr::MultisampleSamples, samples));
    } else {
        ev.push(SetupEvent::Attr(SdlGlAttr::MultisampleBuffers, 0));
        ev.push(SetupEvent::Attr(SdlGlAttr::MultisampleSamples, 0));
    }
    SetupPlan { events: ev, extended, final_safe: p.safe }
}
pub fn gl_setup_attributes<S: SdlGlBackend, H: EngineHost>(sdl: &mut S, host: &mut H, glw: &mut GlwState, profile: ProfileFlags) -> SetupPlan {
    let gldebug_active = !profile.gles && !profile.gl_static && host.check_parm("-gldebug") && host.developer() >= 1;
    let params = SetupAttributesParams {
        safe: glw.safe, desktop_bits_pixel: glw.desktop_bits_pixel,
        stencil_bits: host.cvar_int("gl_stencilbits"), msaa: host.cvar_int("gl_msaa"),
        profile, gldebug_active,
    };
    let plan = gl_setup_attributes_plan(&params);
    for e in &plan.events {
        match e {
            SetupEvent::Hint(n, v) => sdl.set_hint(n, v),
            SetupEvent::ResetAttributes => sdl.reset_attributes(),
            SetupEvent::Attr(a, v) => sdl.set_attribute(*a, *v),
            SetupEvent::MsgDev(l, m) => host.msg_dev(*l, m.clone()),
            SetupEvent::Msg(m) => host.msg(m.clone()),
        }
    }
    if plan.extended { glw.extended = true; }
    glw.safe = plan.final_safe;
    plan
}

// ---- GL_CheckExtension ----
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtensionCheckOutcome { Enabled, Failed, DisabledByCvar, MissingExtensionString }
pub fn extension_name_needs_string_check(name: &str) -> bool {
    let b = name.as_bytes();
    b.get(2) == Some(&b'_') || b.get(3) == Some(&b'_')
}
pub fn gl_check_extension<S: SdlGlBackend, H: EngineHost>(
    cfg: &mut GlConfig, host: &mut H, sdl: &mut S, name: &str,
    funcs: Option<&[DllFunc]>, cvarname: Option<&str>, r_ext: usize, gl_static: bool,
) -> ExtensionCheckOutcome {
    host.msg_dev(D_NOTE, format!("GL_CheckExtension: {name} "));
    if let Some(cv) = cvarname {
        let parm = host.cvar_get_int(cv, "1", "glconfig", &format!("enable or disable {name}"));
        if parm == 0 || (host.cvar_int("gl_extensions") == 0 && r_ext != GL_OPENGL_110) {
            host.msg_dev(D_NOTE, "- disabled\n".into());
            cfg.set_extension(r_ext, false);
            return ExtensionCheckOutcome::DisabledByCvar;
        }
        cfg.set_extension(r_ext, true);
    }
    if extension_name_needs_string_check(name) && !cfg.extensions_string.contains(name) {
        cfg.set_extension(r_ext, false);
        host.msg_dev(D_NOTE, "- ^1failed\n".into());
        return ExtensionCheckOutcome::MissingExtensionString;
    }
    let funcs = funcs.unwrap_or(&[]);
    if !gl_static {
        for f in funcs { sdl.clear_function_slot(f.slot); sdl.set_function_slot(f.slot, None); }
    }
    cfg.set_extension(r_ext, true);
    if !gl_static {
        for f in funcs {
            let addr = gl_get_proc_address(sdl, host, ProcAddressKind::Sdl, f.name);
            if addr.is_none() { cfg.set_extension(r_ext, false); } else { sdl.set_function_slot(f.slot, addr); }
        }
    }
    if cfg.support(r_ext) {
        host.msg_dev(D_NOTE, "- ^2enabled\n".into());
        ExtensionCheckOutcome::Enabled
    } else {
        host.msg_dev(D_NOTE, "- ^1failed\n".into());
        ExtensionCheckOutcome::Failed
    }
}

// ---- GL_InitExtensionsGLES / BigGL / общие ----
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InitProfile { BigGl, Gles }

pub fn gl_init_extensions_gles<S: SdlGlBackend, G: GlBackend, H: EngineHost>(
    cfg: &mut GlConfig, host: &mut H, sdl: &mut S, gl: &mut G,
) {
    cfg.set_extension(GL_DRAW_RANGEELEMENTS_EXT, true);
    cfg.set_extension(GL_ARB_MULTITEXTURE, true);
    cfg.max_texture_units = gl.get_integerv_value(GlPname::MaxTextureUnitsArb);
    cfg.max_texture_coords = 4;
    cfg.max_texture_units = 4;
    cfg.set_extension(GL_ENV_COMBINE_EXT, true);
    cfg.set_extension(GL_DOT3_ARB_EXT, true);
    cfg.set_extension(GL_TEXTURE_3D_EXT, false);
    cfg.set_extension(GL_SGIS_MIPMAPS_EXT, true);
    cfg.set_extension(GL_ARB_VERTEX_BUFFER_OBJECT_EXT_IDX, true);
    gl_check_extension(cfg, host, sdl, "GL_OES_texture_cube_map", None, Some("gl_texture_cubemap"), GL_TEXTURECUBEMAP_EXT, false);
    if cfg.support(GL_TEXTURECUBEMAP_EXT) {
        cfg.max_cubemap_size = gl.get_integerv_value(GlPname::MaxCubeMapTextureSizeArb);
    }
    cfg.set_extension(GL_ARB_SEAMLESS_CUBEMAP, false);
    cfg.set_extension(GL_EXT_POINTPARAMETERS, false);
    gl_check_extension(cfg, host, sdl, "GL_OES_texture_npot", None, Some("gl_texture_npot"), GL_ARB_TEXTURE_NPOT_EXT, false);
    cfg.set_extension(GL_TEXTURE_COMPRESSION_EXT, false);
    cfg.set_extension(GL_CUSTOM_VERTEX_ARRAY_EXT, false);
    cfg.set_extension(GL_CLAMPTOEDGE_EXT, true);
    cfg.set_extension(GL_ANISOTROPY_EXT, false);
    cfg.set_extension(GL_TEXTURE_LODBIAS, false);
    cfg.set_extension(GL_CLAMP_TEXBORDER_EXT, false);
    cfg.set_extension(GL_BLEND_MINMAX_EXT, false);
    cfg.set_extension(GL_BLEND_SUBTRACT_EXT, false);
    cfg.set_extension(GL_SEPARATESTENCIL_EXT, false);
    cfg.set_extension(GL_STENCILTWOSIDE_EXT, false);
    cfg.set_extension(GL_TEXTURE_ENV_ADD_EXT, false);
    cfg.set_extension(GL_SHADER_OBJECTS_EXT, false);
    cfg.set_extension(GL_SHADER_GLSL100_EXT_IDX, false);
    cfg.set_extension(GL_VERTEX_SHADER_EXT, false);
    cfg.set_extension(GL_FRAGMENT_SHADER_EXT, false);
    cfg.set_extension(GL_SHADOW_EXT, false);
    cfg.set_extension(GL_ARB_DEPTH_FLOAT_EXT, false);
    cfg.set_extension(GL_OCCLUSION_QUERIES_EXT, false);
    gl_check_extension(cfg, host, sdl, "GL_OES_depth_texture", None, Some("gl_depthtexture"), GL_DEPTH_TEXTURE, false);
    cfg.tex_rectangle = 0;
    cfg.max_2d_rectangle_size = 0;
    host.cvar_full_set_readonly("gl_allow_mirrors", "0");
}

pub fn gl_init_extensions_big_gl<S: SdlGlBackend, G: GlBackend, H: EngineHost>(
    cfg: &mut GlConfig, glw: &GlwState, host: &mut H, sdl: &mut S, gl: &mut G, gl_static: bool,
) {
    let chk = |cfg: &mut GlConfig, host: &mut H, sdl: &mut S, n: &str, f: Option<&[DllFunc]>, cv: Option<&str>, e: usize| {
        gl_check_extension(cfg, host, sdl, n, f, cv, e, gl_static)
    };
    chk(cfg, host, sdl, "glDrawRangeElements", Some(DRAW_RANGE_ELEMENTS_FUNCS), Some("gl_drawrangeelments"), GL_DRAW_RANGEELEMENTS_EXT);
    if !cfg.support(GL_DRAW_RANGEELEMENTS_EXT) {
        chk(cfg, host, sdl, "GL_EXT_draw_range_elements", Some(DRAW_RANGE_ELEMENTS_EXT_FUNCS), Some("gl_drawrangeelments"), GL_DRAW_RANGEELEMENTS_EXT);
    }
    cfg.max_texture_units = 1; cfg.max_texture_coords = 1; cfg.max_teximage_units = 1;
    chk(cfg, host, sdl, "GL_ARB_multitexture", Some(MULTITEXTURE_FUNCS), Some("gl_arb_multitexture"), GL_ARB_MULTITEXTURE);
    if cfg.support(GL_ARB_MULTITEXTURE) {
        cfg.max_texture_units = gl.get_integerv_value(GlPname::MaxTextureUnitsArb);
        chk(cfg, host, sdl, "GL_ARB_texture_env_combine", None, Some("gl_texture_env_combine"), GL_ENV_COMBINE_EXT);
        if !cfg.support(GL_ENV_COMBINE_EXT) {
            chk(cfg, host, sdl, "GL_EXT_texture_env_combine", None, Some("gl_texture_env_combine"), GL_ENV_COMBINE_EXT);
        }
        if cfg.support(GL_ENV_COMBINE_EXT) {
            chk(cfg, host, sdl, "GL_ARB_texture_env_dot3", None, Some("gl_texture_env_dot3"), GL_DOT3_ARB_EXT);
        }
    } else {
        chk(cfg, host, sdl, "GL_SGIS_multitexture", Some(SGIS_MULTITEXTURE_FUNCS), Some("gl_sgis_multitexture"), GL_ARB_MULTITEXTURE);
        if cfg.support(GL_ARB_MULTITEXTURE) { cfg.max_texture_units = 2; }
    }
    if cfg.max_texture_units == 1 { cfg.set_extension(GL_ARB_MULTITEXTURE, false); }
    chk(cfg, host, sdl, "GL_EXT_texture3D", Some(TEXTURE3D_EXT_FUNCS), Some("gl_texture_3d"), GL_TEXTURE_3D_EXT);
    if cfg.support(GL_TEXTURE_3D_EXT) {
        cfg.max_3d_texture_size = gl.get_integerv_value(GlPname::Max3dTextureSize);
        if cfg.max_3d_texture_size < 32 {
            cfg.set_extension(GL_TEXTURE_3D_EXT, false);
            host.msg_dev(D_ERROR, "GL_EXT_texture3D reported bogus GL_MAX_3D_TEXTURE_SIZE, disabled\n".into());
        }
    }
    chk(cfg, host, sdl, "GL_SGIS_generate_mipmap", None, Some("gl_sgis_generate_mipmaps"), GL_SGIS_MIPMAPS_EXT);
    chk(cfg, host, sdl, "GL_ARB_texture_cube_map", None, Some("gl_texture_cubemap"), GL_TEXTURECUBEMAP_EXT);
    if cfg.support(GL_TEXTURECUBEMAP_EXT) {
        cfg.max_cubemap_size = gl.get_integerv_value(GlPname::MaxCubeMapTextureSizeArb);
        chk(cfg, host, sdl, "GL_ARB_seamless_cube_map", None, Some("gl_seamless_cubemap"), GL_ARB_SEAMLESS_CUBEMAP);
    }
    chk(cfg, host, sdl, "GL_EXT_point_parameters", Some(POINT_PARAMETERS_FUNCS), None, GL_EXT_POINTPARAMETERS);
    chk(cfg, host, sdl, "GL_ARB_texture_non_power_of_two", None, Some("gl_texture_npot"), GL_ARB_TEXTURE_NPOT_EXT);
    chk(cfg, host, sdl, "GL_ARB_texture_compression", Some(TEXTURE_COMPRESSION_FUNCS), Some("gl_dds_hardware_support"), GL_TEXTURE_COMPRESSION_EXT);
    chk(cfg, host, sdl, "GL_EXT_compiled_vertex_array", Some(COMPILED_VERTEX_ARRAY_FUNCS), Some("gl_cva_support"), GL_CUSTOM_VERTEX_ARRAY_EXT);
    if !cfg.support(GL_CUSTOM_VERTEX_ARRAY_EXT) {
        chk(cfg, host, sdl, "GL_SGI_compiled_vertex_array", Some(COMPILED_VERTEX_ARRAY_FUNCS), Some("gl_cva_support"), GL_CUSTOM_VERTEX_ARRAY_EXT);
    }
    chk(cfg, host, sdl, "GL_EXT_texture_edge_clamp", None, Some("gl_clamp_to_edge"), GL_CLAMPTOEDGE_EXT);
    if !cfg.support(GL_CLAMPTOEDGE_EXT) {
        chk(cfg, host, sdl, "GL_SGIS_texture_edge_clamp", None, Some("gl_clamp_to_edge"), GL_CLAMPTOEDGE_EXT);
    }
    cfg.max_texture_anisotropy = 0.0;
    chk(cfg, host, sdl, "GL_EXT_texture_filter_anisotropic", None, Some("gl_ext_anisotropic_filter"), GL_ANISOTROPY_EXT);
    if cfg.support(GL_ANISOTROPY_EXT) {
        cfg.max_texture_anisotropy = gl.get_floatv_value(GlPname::MaxTextureMaxAnisotropyExt);
    }
    chk(cfg, host, sdl, "GL_EXT_texture_lod_bias", None, Some("gl_ext_texture_lodbias"), GL_TEXTURE_LODBIAS);
    if cfg.support(GL_TEXTURE_LODBIAS) {
        cfg.max_texture_lodbias = gl.get_floatv_value(GlPname::MaxTextureLodBiasExt);
    }
    chk(cfg, host, sdl, "GL_ARB_texture_border_clamp", None, Some("gl_ext_texborder_clamp"), GL_CLAMP_TEXBORDER_EXT);
    chk(cfg, host, sdl, "GL_EXT_blend_minmax", Some(BLEND_EQUATION_FUNCS), Some("gl_ext_customblend"), GL_BLEND_MINMAX_EXT);
    chk(cfg, host, sdl, "GL_EXT_blend_subtract", Some(BLEND_EQUATION_FUNCS), Some("gl_ext_customblend"), GL_BLEND_SUBTRACT_EXT);
    chk(cfg, host, sdl, "glStencilOpSeparate", Some(GL2_SEPARATE_STENCIL_FUNCS), Some("gl_separate_stencil"), GL_SEPARATESTENCIL_EXT);
    if !cfg.support(GL_SEPARATESTENCIL_EXT) {
        chk(cfg, host, sdl, "GL_ATI_separate_stencil", Some(ATI_SEPARATE_STENCIL_FUNCS), Some("gl_separate_stencil"), GL_SEPARATESTENCIL_EXT);
    }
    chk(cfg, host, sdl, "GL_EXT_stencil_two_side", Some(STENCILTWOSIDE_FUNCS), Some("gl_stenciltwoside"), GL_STENCILTWOSIDE_EXT);
    chk(cfg, host, sdl, "GL_ARB_vertex_buffer_object", Some(VBO_FUNCS), Some("gl_vertex_buffer_object"), GL_ARB_VERTEX_BUFFER_OBJECT_EXT_IDX);
    if !gl_static && sdl.function_slot("glDrawRangeElementsEXT").is_none() {
        let v = sdl.function_slot("glDrawRangeElements");
        sdl.set_function_slot("glDrawRangeElementsEXT", v);
    }
    chk(cfg, host, sdl, "GL_ARB_texture_env_add", None, Some("gl_texture_env_add"), GL_TEXTURE_ENV_ADD_EXT);
    chk(cfg, host, sdl, "GL_ARB_shader_objects", Some(SHADER_OBJECTS_FUNCS), Some("gl_shaderobjects"), GL_SHADER_OBJECTS_EXT);
    chk(cfg, host, sdl, "GL_ARB_shading_language_100", None, Some("gl_glslprogram"), GL_SHADER_GLSL100_EXT_IDX);
    chk(cfg, host, sdl, "GL_ARB_vertex_shader", Some(VERTEX_SHADER_FUNCS), Some("gl_vertexshader"), GL_VERTEX_SHADER_EXT);
    chk(cfg, host, sdl, "GL_ARB_fragment_shader", None, Some("gl_pixelshader"), GL_FRAGMENT_SHADER_EXT);
    chk(cfg, host, sdl, "GL_ARB_depth_texture", None, Some("gl_depthtexture"), GL_DEPTH_TEXTURE);
    chk(cfg, host, sdl, "GL_ARB_shadow", None, Some("gl_arb_shadow"), GL_SHADOW_EXT);
    chk(cfg, host, sdl, "GL_ARB_texture_float", None, Some("gl_arb_texture_float"), GL_ARB_TEXTURE_FLOAT_EXT);
    chk(cfg, host, sdl, "GL_ARB_depth_buffer_float", None, Some("gl_arb_depth_float"), GL_ARB_DEPTH_FLOAT_EXT);
    if glw.extended {
        chk(cfg, host, sdl, "GL_ARB_debug_output", Some(DEBUG_OUTPUT_FUNCS), Some("gl_debug_output"), GL_DEBUG_OUTPUT);
    }
    chk(cfg, host, sdl, "GL_ARB_occlusion_query", Some(OCCLUSION_FUNCS), Some("gl_occlusion_queries"), GL_OCCLUSION_QUERIES_EXT);
    if cfg.support(GL_SHADER_GLSL100_EXT_IDX) {
        cfg.max_texture_coords = gl.get_integerv_value(GlPname::MaxTextureCoordsArb);
        cfg.max_teximage_units = gl.get_integerv_value(GlPname::MaxTexImageUnitsArb);
    } else {
        cfg.max_texture_coords = cfg.max_texture_units;
        cfg.max_teximage_units = cfg.max_texture_units;
    }
    if cfg.extensions_string.contains("GL_NV_texture_rectangle") {
        cfg.tex_rectangle = GL_TEXTURE_RECTANGLE_NV_VALUE;
        cfg.max_2d_rectangle_size = gl.get_integerv_value(GlPname::MaxRectangleTextureSizeNv);
    } else if cfg.extensions_string.contains("GL_EXT_texture_rectangle") {
        cfg.tex_rectangle = GL_TEXTURE_RECTANGLE_EXT_VALUE;
        cfg.max_2d_rectangle_size = gl.get_integerv_value(GlPname::MaxRectangleTextureSizeExt);
    } else {
        cfg.tex_rectangle = 0;
        cfg.max_2d_rectangle_size = 0;
    }
    let aniso = bound(0.0f32, host.cvar_float("gl_texture_anisotropy"), cfg.max_texture_anisotropy);
    host.cvar_set("gl_anisotropy", &format!("{aniso:.6}"));
    if !gl_static && cfg.support(GL_DEBUG_OUTPUT) {
        if host.developer() >= D_ERROR {
            host.msg_dev(D_NOTE, "Installing GL_DebugOutput...\n".into());
            gl.debug_message_callback();
        }
        if host.developer() >= D_WARN { gl.enable_debug_synchronous(); }
        if host.developer() >= D_NOTE { gl.debug_message_control_low(); }
    }
}

pub fn gl_init_extensions<S: SdlGlBackend, G: GlBackend, H: EngineHost>(
    cfg: &mut GlConfig, glw: &mut GlwState, frames: &mut FrameCounters,
    host: &mut H, sdl: &mut S, gl: &mut G, profile: InitProfile, gl_static: bool, is_windows: bool,
) {
    gl_check_extension(cfg, host, sdl, "OpenGL 1.1.0", Some(OPENGL_110_FUNCS), None, GL_OPENGL_110, gl_static);
    cfg.vendor_string = gl.get_string(GlStringName::Vendor).unwrap_or_default();
    cfg.renderer_string = gl.get_string(GlStringName::Renderer).unwrap_or_default();
    cfg.version_string = gl.get_string(GlStringName::Version).unwrap_or_default();
    cfg.extensions_string = gl.get_string(GlStringName::Extensions).unwrap_or_default();
    host.msg_dev(D_INFO, format!("Video: {}\n", cfg.renderer_string));
    match profile {
        InitProfile::Gles => gl_init_extensions_gles(cfg, host, sdl, gl),
        InitProfile::BigGl => gl_init_extensions_big_gl(cfg, glw, host, sdl, gl, gl_static),
    }
    cfg.max_2d_texture_size = 0;
    cfg.max_2d_texture_size = gl.get_integerv_value(GlPname::MaxTextureSize);
    if cfg.max_2d_texture_size <= 0 { cfg.max_2d_texture_size = 256; }
    host.cvar_get_int("gl_max_texture_size", "0", "init", "opengl texture max dims");
    host.cvar_set("gl_max_texture_size", &format!("{}", cfg.max_2d_texture_size));
    cfg.max_vertex_uniforms = gl.get_integerv_value(GlPname::MaxVertexUniformComponentsArb);
    cfg.max_vertex_attribs = gl.get_integerv_value(GlPname::MaxVertexAttribsArb);
    let aniso = bound(0.0f32, host.cvar_float("gl_texture_anisotropy"), cfg.max_texture_anisotropy);
    host.cvar_set("gl_anisotropy", &format!("{aniso:.6}"));
    if !cfg.support(GL_SGIS_MIPMAPS_EXT) { cfg.set_extension(GL_ARB_TEXTURE_NPOT_EXT, false); }
    if cfg.support(GL_TEXTURE_COMPRESSION_EXT) { host.add_image_flag("IL_DDS_HARDWARE"); }
    if is_windows && cfg.renderer_string.contains("gdi") { host.cvar_set_float("gl_finish", 1.0); }
    glw.initialized = true;
    frames.framecount = 1;
    frames.visframecount = 1;
}

// ---- Жизненный цикл контекста ----
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ContextFlags { pub nanogl: bool, pub wes: bool }

pub fn gl_create_context<S: SdlGlBackend, H: EngineHost>(
    cfg: &mut GlConfig, glstate: &mut GlStateMinimal, glw: &mut GlwState,
    host: &mut H, sdl: &mut S, flags: ContextFlags,
) -> bool {
    if flags.nanogl { host.nano_gl_init(); }
    match sdl.create_context(host.window_handle()) {
        None => {
            host.msg_dev(D_ERROR, format!("GL_CreateContext: {}\n", sdl.get_error()));
            gl_delete_context(sdl, glw)
        }
        Some(ctx) => {
            glw.context = Some(ctx);
            let r = sdl.get_attribute(SdlGlAttr::RedSize);
            let g = sdl.get_attribute(SdlGlAttr::GreenSize);
            let b = sdl.get_attribute(SdlGlAttr::BlueSize);
            cfg.color_bits = r + g + b;
            cfg.alpha_bits = sdl.get_attribute(SdlGlAttr::AlphaSize);
            cfg.depth_bits = sdl.get_attribute(SdlGlAttr::DepthSize);
            cfg.stencil_bits = sdl.get_attribute(SdlGlAttr::StencilSize);
            glstate.stencil_enabled = cfg.stencil_bits != 0;
            cfg.msaa_samples = sdl.get_attribute(SdlGlAttr::MultisampleSamples);
            if flags.wes { host.wes_init(); }
            true
        }
    }
}
pub fn gl_update_context<S: SdlGlBackend, H: EngineHost>(glw: &mut GlwState, host: &mut H, sdl: &mut S) -> bool {
    let ctx = glw.context.unwrap_or(0);
    if sdl.make_current(host.window_handle(), ctx).is_err() {
        host.msg_dev(D_ERROR, format!("GL_UpdateContext: {}", sdl.get_error()));
        return gl_delete_context(sdl, glw);
    }
    true
}
pub fn gl_delete_context<S: SdlGlBackend>(sdl: &mut S, glw: &mut GlwState) -> bool {
    if let Some(ctx) = glw.context.take() { sdl.delete_context(ctx); }
    false
}

/// Чистая часть `-safegl` из `R_Init_OpenGL`.
pub fn parse_safegl_parm(current_safe: i32, parm: Option<&str>) -> i32 {
    let mut safe = current_safe;
    if safe == 0 {
        if let Some(s) = parm {
            safe = atoi_c(s);
            if safe < SAFE_NOACC || safe > SAFE_DONTCARE { safe = SAFE_DONTCARE; }
        }
    }
    safe
}
pub fn safe_in_range(safe: i32) -> bool { safe >= SAFE_NO && safe <= SAFE_DONTCARE }

pub fn r_init_open_gl<S: SdlGlBackend, H: EngineHost>(
    glw: &mut GlwState, host: &mut H, sdl: &mut S, profile: ProfileFlags,
) -> bool {
    let mode = sdl.current_display_mode(0);
    glw.desktop_bits_pixel = sdl.bits_per_pixel(mode.format);
    glw.desktop_width = mode.w;
    glw.desktop_height = mode.h;
    let parm = if glw.safe == 0 { host.parm_from_cmdline("-safegl") } else { None };
    glw.safe = parse_safegl_parm(glw.safe, parm.as_deref());
    if !safe_in_range(glw.safe) { return false; }
    gl_setup_attributes(sdl, host, glw, profile);
    if let Err(e) = sdl.load_library(None) {
        let err = if e.is_empty() { sdl.get_error() } else { e };
        host.msg_dev(D_ERROR, format!("Couldn't initialize OpenGL: {err}\n"));
        return false;
    }
    host.vid_set_mode()
}
pub fn r_free_open_gl<S: SdlGlBackend, H: EngineHost>(cfg: &mut GlConfig, glw: &mut GlwState, host: &mut H, sdl: &mut S) {
    gl_delete_context(sdl, glw);
    host.vid_destroy_window();
    sdl.unload_library();
    cfg.clear_extensions();
    glw.initialized = false;
}

#[cfg(test)]
mod tests {
    use super::*;
    fn profile(windows: bool) -> ProfileFlags { ProfileFlags { windows, ..Default::default() } }
    fn plan(safe: i32, bpp: i32, msaa: i32) -> SetupPlan {
        gl_setup_attributes_plan(&SetupAttributesParams {
            safe, desktop_bits_pixel: bpp, stencil_bits: 8, msaa,
            profile: profile(true), gldebug_active: false,
        })
    }
    fn attrs(p: &SetupPlan) -> Vec<(SdlGlAttr, i32)> {
        p.events.iter().filter_map(|e| if let SetupEvent::Attr(a, v) = e { Some((*a, *v)) } else { None }).collect()
    }

    #[test]
    fn tables_counts_and_aliases() {
        assert_eq!(OPENGL_110_FUNCS.len(), 116);
        assert_eq!(POINT_PARAMETERS_FUNCS.len(), 2);
        assert_eq!(DEBUG_OUTPUT_FUNCS.len(), 4);
        assert_eq!(MULTITEXTURE_FUNCS.len(), 7);
        assert_eq!(MULTITEXTURE_FUNCS[5].slot, "glClientActiveTexture");
        assert_eq!(MULTITEXTURE_FUNCS[6].name, "glClientActiveTextureARB");
        assert_eq!(TEXTURE3D_EXT_FUNCS[0].slot, "glTexImage3D");
        assert_eq!(SHADER_OBJECTS_FUNCS.len(), 45);
        assert_eq!(VERTEX_SHADER_FUNCS.len(), 6);
        assert_eq!(VBO_FUNCS.len(), 8);
        assert_eq!(OCCLUSION_FUNCS.len(), 8);
        assert_eq!(TEXTURE_COMPRESSION_FUNCS.len(), 7);
        assert_eq!(OPENGL_110_FUNCS[0].name, "glClearColor");
        assert_eq!(OPENGL_110_FUNCS[115].name, "glFogi");
        let total: usize = [OPENGL_110_FUNCS.len(), POINT_PARAMETERS_FUNCS.len(),
            DRAW_RANGE_ELEMENTS_FUNCS.len(), DRAW_RANGE_ELEMENTS_EXT_FUNCS.len(), DEBUG_OUTPUT_FUNCS.len(),
            SGIS_MULTITEXTURE_FUNCS.len(), MULTITEXTURE_FUNCS.len(), COMPILED_VERTEX_ARRAY_FUNCS.len(),
            TEXTURE3D_EXT_FUNCS.len(), ATI_SEPARATE_STENCIL_FUNCS.len(), GL2_SEPARATE_STENCIL_FUNCS.len(),
            STENCILTWOSIDE_FUNCS.len(), BLEND_EQUATION_FUNCS.len(), SHADER_OBJECTS_FUNCS.len(),
            VERTEX_SHADER_FUNCS.len(), VBO_FUNCS.len(), OCCLUSION_FUNCS.len(), TEXTURE_COMPRESSION_FUNCS.len()]
            .into_iter().sum();
        assert_eq!(total, 218);
    }

    #[test]
    fn setup_plan_safe0_bpp32_msaa() {
        let p = plan(0, 32, 4);
        assert_eq!(attrs(&p), vec![
            (SdlGlAttr::DoubleBuffer, 1), (SdlGlAttr::DepthSize, 24),
            (SdlGlAttr::AlphaSize, 8), (SdlGlAttr::RedSize, 8), (SdlGlAttr::GreenSize, 8),
            (SdlGlAttr::BlueSize, 8), (SdlGlAttr::StencilSize, 8),
            (SdlGlAttr::MultisampleBuffers, 1), (SdlGlAttr::MultisampleSamples, 4)]);
        assert_eq!(p.final_safe, 0);
        // не-Windows: хинты первыми
        let p2 = gl_setup_attributes_plan(&SetupAttributesParams { safe: 0, desktop_bits_pixel: 16, stencil_bits: 0, msaa: 3, profile: profile(false), gldebug_active: false });
        assert!(matches!(p2.events[0], SetupEvent::Hint(ref n, _) if n == "SDL_VIDEO_X11_XRANDR"));
        let a2 = attrs(&p2);
        assert!(a2.contains(&(SdlGlAttr::RedSize, 5)) && a2.contains(&(SdlGlAttr::GreenSize, 6)));
        assert!(a2.contains(&(SdlGlAttr::MultisampleBuffers, 0))); // msaa=3 невалиден
    }

    #[test]
    fn setup_plan_safe_levels_and_early_return() {
        // safe=1: accel + depth24; safe=2: depth8, RGB ещё есть (2<NOATTRIB=3);
        // safe=3: без RGB; safe=4: без stencil/msaa; safe=5: -1 и только doublebuffer
        assert!(attrs(&plan(1, 32, 0)).contains(&(SdlGlAttr::AcceleratedVisual, 1)));
        let a2 = attrs(&plan(2, 32, 0));
        assert!(a2.contains(&(SdlGlAttr::DepthSize, 8)) && a2.contains(&(SdlGlAttr::RedSize, 8)));
        let a3 = attrs(&plan(3, 32, 2));
        assert!(!a3.iter().any(|(a, _)| *a == SdlGlAttr::RedSize));
        assert!(a3.contains(&(SdlGlAttr::StencilSize, 8)) && a3.contains(&(SdlGlAttr::MultisampleSamples, 2)));
        let a4 = attrs(&plan(4, 32, 4));
        assert!(!a4.iter().any(|(a, _)| *a == SdlGlAttr::StencilSize));
        let p5 = plan(5, 32, 4);
        assert_eq!(p5.final_safe, -1);
        assert_eq!(attrs(&p5), vec![(SdlGlAttr::DoubleBuffer, 1)]);
    }

    #[test]
    fn setup_plan_gles_and_gldebug() {
        let gles = gl_setup_attributes_plan(&SetupAttributesParams {
            safe: 0, desktop_bits_pixel: 32, stencil_bits: 0, msaa: 0,
            profile: ProfileFlags { windows: true, gles: true, nanogl: true, ..Default::default() }, gldebug_active: true });
        let a = attrs(&gles);
        assert!(a.contains(&(SdlGlAttr::ContextProfileMask, SDL_GL_CONTEXT_PROFILE_ES)));
        assert!(a.contains(&(SdlGlAttr::ContextMajorVersion, 1)));
        assert!(!gles.extended);
        let dbg = gl_setup_attributes_plan(&SetupAttributesParams {
            safe: 0, desktop_bits_pixel: 32, stencil_bits: 0, msaa: 0,
            profile: profile(true), gldebug_active: true });
        assert!(dbg.extended && attrs(&dbg).contains(&(SdlGlAttr::ContextFlags, SDL_GL_CONTEXT_DEBUG_FLAG)));
    }

    #[test]
    fn setup_attributes_applies_via_backend() {
        let mut sdl = FakeSdlGlBackend::new();
        let mut host = FakeEngineHost::new();
        host.set_cvar("gl_stencilbits", 8, 8.0);
        host.set_cvar("gl_msaa", 4, 4.0);
        let mut glw = GlwState { desktop_bits_pixel: 32, ..Default::default() };
        gl_setup_attributes(&mut sdl, &mut host, &mut glw, profile(true));
        assert_eq!(sdl.get_attribute(SdlGlAttr::StencilSize), 8);
        assert_eq!(sdl.get_attribute(SdlGlAttr::MultisampleSamples), 4);
        assert!(host.msgs.iter().any(|m| m == "bpp 32\n"));
    }

    #[test]
    fn debug_output_thresholds() {
        // ERROR: <3 молчит; DEPRECATED/UNDEFINED: <2; PORTABILITY/PERF: <5; OTHER: <=5
        assert!(gl_debug_output(2, GL_DEBUG_TYPE_ERROR_ARB_VALUE, "x").is_none());
        assert_eq!(gl_debug_output(3, GL_DEBUG_TYPE_ERROR_ARB_VALUE, "x").unwrap(), "^1OpenGL Error:^7 x\n");
        assert!(gl_debug_output(1, GL_DEBUG_TYPE_DEPRECATED_BEHAVIOR_ARB_VALUE, "x").is_none());
        assert!(gl_debug_output(2, GL_DEBUG_TYPE_UNDEFINED_BEHAVIOR_ARB_VALUE, "x").is_some());
        assert!(gl_debug_output(4, GL_DEBUG_TYPE_PORTABILITY_ARB_VALUE, "x").is_none());
        assert!(gl_debug_output(5, GL_DEBUG_TYPE_PERFORMANCE_ARB_VALUE, "x").is_some());
        assert!(gl_debug_output(5, GL_DEBUG_TYPE_OTHER_ARB_VALUE, "x").is_none());
        assert_eq!(gl_debug_output(6, 0xFFFF, "x").unwrap(), "OpenGL: x\n");
    }

    #[test]
    fn check_extension_paths() {
        let mut cfg = GlConfig { extensions_string: "GL_ARB_multitexture GL_EXT_texture3D".into(), ..Default::default() };
        let mut host = FakeEngineHost::new();
        host.set_cvar("gl_extensions", 1, 1.0);
        let mut sdl = FakeSdlGlBackend::new();
        // успех (все proc есть)
        let o = gl_check_extension(&mut cfg, &mut host, &mut sdl, "GL_ARB_multitexture", Some(MULTITEXTURE_FUNCS), Some("gl_arb_multitexture"), GL_ARB_MULTITEXTURE, false);
        assert_eq!(o, ExtensionCheckOutcome::Enabled);
        assert!(cfg.support(GL_ARB_MULTITEXTURE));
        assert_eq!(sdl.function_slot("glMultiTexCoord1f"), Some(0x1000));
        // отсутствует proc -> failed
        sdl.proc_missing.insert("glTexImage3DEXT".into());
        let o2 = gl_check_extension(&mut cfg, &mut host, &mut sdl, "GL_EXT_texture3D", Some(TEXTURE3D_EXT_FUNCS), Some("gl_texture_3d"), GL_TEXTURE_3D_EXT, false);
        assert_eq!(o2, ExtensionCheckOutcome::Failed);
        assert!(!cfg.support(GL_TEXTURE_3D_EXT));
        // нет в extensions_string (имя с '_' на поз.2)
        let o3 = gl_check_extension(&mut cfg, &mut host, &mut sdl, "GL_ARB_occlusion_query", Some(OCCLUSION_FUNCS), Some("gl_occlusion_queries"), GL_OCCLUSION_QUERIES_EXT, false);
        assert_eq!(o3, ExtensionCheckOutcome::MissingExtensionString);
        // cvar=0 -> disabled
        host.set_cvar("gl_arb_multitexture", 0, 0.0);
        let o4 = gl_check_extension(&mut cfg, &mut host, &mut sdl, "GL_ARB_multitexture", Some(MULTITEXTURE_FUNCS), Some("gl_arb_multitexture"), GL_ARB_MULTITEXTURE, false);
        assert_eq!(o4, ExtensionCheckOutcome::DisabledByCvar);
        assert!(!cfg.support(GL_ARB_MULTITEXTURE));
        // gl_extensions=0 отключает всё кроме базы
        host.set_cvar("gl_arb_multitexture", 1, 1.0);
        host.set_cvar("gl_extensions", 0, 0.0);
        let o5 = gl_check_extension(&mut cfg, &mut host, &mut sdl, "GL_ARB_multitexture", None, Some("gl_arb_multitexture"), GL_ARB_MULTITEXTURE, false);
        assert_eq!(o5, ExtensionCheckOutcome::DisabledByCvar);
        let o6 = gl_check_extension(&mut cfg, &mut host, &mut sdl, "OpenGL 1.1.0", Some(OPENGL_110_FUNCS), None, GL_OPENGL_110, false);
        assert_eq!(o6, ExtensionCheckOutcome::Enabled);
        // имя без '_' на поз.2/3 обходит проверку строки
        assert!(!extension_name_needs_string_check("glDrawRangeElements"));
        assert!(extension_name_needs_string_check("GL_EXT_texture3D"));
    }

    #[test]
    fn context_lifecycle_and_swap() {
        let mut cfg = GlConfig::default();
        let mut st = GlStateMinimal::default();
        let mut glw = GlwState::default();
        let mut host = FakeEngineHost::new();
        let mut sdl = FakeSdlGlBackend::new();
        sdl.attrs.insert(SdlGlAttr::RedSize, 8); sdl.attrs.insert(SdlGlAttr::GreenSize, 8);
        sdl.attrs.insert(SdlGlAttr::BlueSize, 8); sdl.attrs.insert(SdlGlAttr::AlphaSize, 8);
        sdl.attrs.insert(SdlGlAttr::DepthSize, 24); sdl.attrs.insert(SdlGlAttr::StencilSize, 8);
        sdl.attrs.insert(SdlGlAttr::MultisampleSamples, 4);
        assert!(gl_create_context(&mut cfg, &mut st, &mut glw, &mut host, &mut sdl, ContextFlags::default()));
        assert_eq!(cfg.color_bits, 24);
        assert!(st.stencil_enabled);
        assert_eq!(cfg.msaa_samples, 4);
        assert!(gl_update_context(&mut glw, &mut host, &mut sdl));
        // swap interval: modified -> вызов + сброс флага; ошибка -> лог
        host.set_cvar("gl_swapInterval", 1, 1.0);
        host.cvars.get_mut("gl_swapInterval").unwrap().modified = true;
        gl_update_swap_interval(&mut sdl, &mut host);
        assert_eq!(sdl.swap_intervals, vec![1]);
        assert!(!host.cvar_is_modified("gl_swapInterval"));
        sdl.swap_ok = false; sdl.error = "nope".into();
        host.cvars.get_mut("gl_swapInterval").unwrap().modified = true;
        gl_update_swap_interval(&mut sdl, &mut host);
        assert!(host.logs.iter().any(|(_, m)| m.contains("SDL_GL_SetSwapInterval: nope")));
        // delete всегда false (квирк C)
        assert!(!gl_delete_context(&mut sdl, &mut glw));
        assert!(glw.context.is_none());
        // create fail -> false
        sdl.create_ok = false;
        assert!(!gl_create_context(&mut cfg, &mut st, &mut glw, &mut host, &mut sdl, ContextFlags::default()));
    }

    #[test]
    fn atoi_and_safegl() {
        assert_eq!(atoi_c("  -12abc"), -12);
        assert_eq!(atoi_c("x"), 0);
        assert_eq!(atoi_c(""), 0);
        assert_eq!(atoi_c("+7"), 7);
        assert_eq!(parse_safegl_parm(0, Some("2")), 2);
        assert_eq!(parse_safegl_parm(0, Some("9")), SAFE_DONTCARE);
        assert_eq!(parse_safegl_parm(0, Some("-1")), SAFE_DONTCARE);
        assert_eq!(parse_safegl_parm(3, Some("1")), 3); // preset не трогаем
        assert_eq!(parse_safegl_parm(0, Some("junk")), SAFE_DONTCARE); // atoi=0 < SAFE_NOACC -> DONTCARE
    }

    #[test]
    fn r_init_and_free() {
        let mut glw = GlwState::default();
        let mut host = FakeEngineHost::new();
        host.parm_values.insert("-safegl".into(), "2".into());
        host.set_cvar("gl_stencilbits", 0, 0.0);
        host.set_cvar("gl_msaa", 0, 0.0);
        let mut sdl = FakeSdlGlBackend::new();
        sdl.display_mode = DisplayMode { w: 1920, h: 1080, format: 1, refresh_rate: 60 };
        assert!(r_init_open_gl(&mut glw, &mut host, &mut sdl, profile(true)));
        assert_eq!((glw.desktop_width, glw.desktop_height, glw.desktop_bits_pixel), (1920, 1080, 32));
        assert_eq!(glw.safe, 2);
        let mut cfg = GlConfig::default();
        cfg.set_extension(GL_ARB_MULTITEXTURE, true);
        glw.initialized = true;
        r_free_open_gl(&mut cfg, &mut glw, &mut host, &mut sdl);
        assert!(!cfg.support(GL_ARB_MULTITEXTURE) && !glw.initialized);
        assert_eq!(host.vid_destroy_count, 1);
        assert_eq!(sdl.unload_count, 1);
        // safe вне диапазона до setup -> false без load
        let mut glw2 = GlwState { safe: 9, ..Default::default() };
        let mut host2 = FakeEngineHost::new();
        let mut sdl2 = FakeSdlGlBackend::new();
        assert!(!r_init_open_gl(&mut glw2, &mut host2, &mut sdl2, profile(true)));
        assert!(sdl2.loaded.is_empty());
    }

    #[test]
    fn init_extensions_biggl_full_fake() {
        let exts = "GL_ARB_multitexture GL_ARB_texture_env_combine GL_ARB_texture_env_dot3 \
            GL_EXT_texture3D GL_SGIS_generate_mipmap GL_ARB_texture_cube_map GL_ARB_seamless_cube_map \
            GL_EXT_point_parameters GL_ARB_texture_non_power_of_two GL_ARB_texture_compression \
            GL_EXT_compiled_vertex_array GL_SGI_compiled_vertex_array GL_EXT_texture_edge_clamp \
            GL_SGIS_texture_edge_clamp GL_EXT_texture_filter_anisotropic GL_EXT_texture_lod_bias \
            GL_ARB_texture_border_clamp GL_EXT_blend_minmax GL_EXT_blend_subtract \
            GL_ATI_separate_stencil GL_EXT_stencil_two_side GL_ARB_vertex_buffer_object \
            GL_ARB_texture_env_add GL_ARB_shader_objects GL_ARB_shading_language_100 \
            GL_ARB_vertex_shader GL_ARB_fragment_shader GL_ARB_depth_texture GL_ARB_shadow \
            GL_ARB_texture_float GL_ARB_depth_buffer_float GL_ARB_debug_output GL_ARB_occlusion_query \
            GL_NV_texture_rectangle GL_EXT_draw_range_elements";
        let mut gl = FakeGlBackend::default();
        gl.strings.insert(GlStringName::Renderer, "FakeGPU".into());
        gl.strings.insert(GlStringName::Extensions, exts.into());
        gl.strings.insert(GlStringName::Vendor, "Fake".into());
        gl.strings.insert(GlStringName::Version, "4.6".into());
        let mut cfg = GlConfig::default();
        let mut glw = GlwState { extended: true, ..Default::default() };
        let mut frames = FrameCounters::default();
        let mut host = FakeEngineHost::new();
        host.developer_level = 5;
        host.set_cvar("gl_extensions", 1, 1.0);
        host.set_cvar("gl_texture_anisotropy", 99, 99.0); // bound -> max 16
        let mut sdl = FakeSdlGlBackend::new();
        gl_init_extensions(&mut cfg, &mut glw, &mut frames, &mut host, &mut sdl, &mut gl, InitProfile::BigGl, false, false);
        assert!(cfg.support(GL_OPENGL_110));
        assert!(cfg.support(GL_ARB_MULTITEXTURE));
        assert_eq!(cfg.max_texture_units, 4);
        assert_eq!(cfg.max_2d_texture_size, 2048);
        assert_eq!(cfg.tex_rectangle, GL_TEXTURE_RECTANGLE_NV_VALUE);
        assert_eq!(cfg.max_2d_rectangle_size, 4096);
        assert!(glw.initialized && frames.framecount == 1 && frames.visframecount == 1);
        assert!(gl.debug_callback && gl.debug_sync && gl.debug_control_low);
        assert!(host.image_flags.contains(&"IL_DDS_HARDWARE".to_string()));
        assert_eq!(host.cvar_float("gl_anisotropy"), 16.0);
        assert!(sdl.function_slot("glDrawRangeElementsEXT").is_some());
    }

    #[test]
    fn init_extensions_gles_fake() {
        let mut gl = FakeGlBackend::default();
        gl.strings.insert(GlStringName::Extensions, "GL_OES_texture_cube_map GL_OES_texture_npot GL_OES_depth_texture".into());
        gl.strings.insert(GlStringName::Renderer, "GLES".into());
        let mut cfg = GlConfig::default();
        let mut glw = GlwState::default();
        let mut frames = FrameCounters::default();
        let mut host = FakeEngineHost::new();
        host.set_cvar("gl_extensions", 1, 1.0);
        let mut sdl = FakeSdlGlBackend::new();
        gl_init_extensions(&mut cfg, &mut glw, &mut frames, &mut host, &mut sdl, &mut gl, InitProfile::Gles, false, false);
        assert_eq!(cfg.max_texture_units, 4); // запрос перебит константой 4
        assert_eq!(cfg.max_texture_coords, 4);
        assert!(cfg.support(GL_SGIS_MIPMAPS_EXT));
        assert!(!cfg.support(GL_TEXTURE_3D_EXT));
        assert_eq!(cfg.tex_rectangle, 0);
        assert!(host.full_set.contains(&("gl_allow_mirrors".to_string(), "0".to_string())));
    }

    #[test]
    fn init_extensions_bogus_3d_and_max2d_fallback() {
        let mut gl = FakeGlBackend::default();
        gl.integers.insert(GlPname::Max3dTextureSize, 16); // <32 -> disable
        gl.integers.insert(GlPname::MaxTextureSize, 0);    // -> 256
        gl.strings.insert(GlStringName::Extensions, "GL_EXT_texture3D GL_ARB_multitexture".into());
        let mut cfg = GlConfig::default();
        let mut glw = GlwState::default();
        let mut frames = FrameCounters::default();
        let mut host = FakeEngineHost::new();
        host.set_cvar("gl_extensions", 1, 1.0);
        let mut sdl = FakeSdlGlBackend::new();
        gl_init_extensions(&mut cfg, &mut glw, &mut frames, &mut host, &mut sdl, &mut gl, InitProfile::BigGl, false, false);
        assert!(!cfg.support(GL_TEXTURE_3D_EXT));
        assert_eq!(cfg.max_2d_texture_size, 256);
    }

    #[test]
    fn trait_defaults_are_neutral() {
        struct NoopSdl;
        impl SdlGlBackend for NoopSdl {}
        struct NoopGl;
        impl GlBackend for NoopGl {}
        struct NoopHost;
        impl EngineHost for NoopHost {}

        let mut s = NoopSdl;
        s.set_hint("SDL_VIDEO_X11_XRANDR", "1");
        s.reset_attributes();
        s.set_attribute(SdlGlAttr::RedSize, 8);
        assert_eq!(s.get_attribute(SdlGlAttr::RedSize), 0);
        assert!(s.gl_get_proc_address("glClear").is_none());
        assert!(s.nano_gl_get_proc_address("glClear").is_none());
        assert!(s.load_library(None).is_err());
        s.unload_library();
        assert!(s.create_context(0xAA).is_none());
        s.delete_context(0xAA);
        assert!(s.make_current(1, 2).is_err());
        assert!(s.set_swap_interval(1).is_err());
        let _ = s.get_error(); // реальный SDL_GetError: строка, не паника
        let _ = s.current_display_mode(0); // зависит от глобального SDL-init
        assert_eq!(s.bits_per_pixel(32 << 8), 32); // SDL_BITSPERPIXEL — чистая формула
        s.clear_function_slot("glClear");
        s.set_function_slot("glClear", Some(1));
        assert!(s.function_slot("glClear").is_none());

        let mut g = NoopGl;
        let mut iv = 42;
        g.get_integerv(GlPname::MaxTextureSize, &mut iv);
        assert_eq!(iv, 0);
        let mut fv = 42.0;
        g.get_floatv(GlPname::MaxTextureSize, &mut fv);
        assert_eq!(fv, 0.0);
        assert!(g.get_string(GlStringName::Vendor).is_none());
        g.debug_message_callback();
        g.enable_debug_synchronous();
        g.debug_message_control_low();

        let mut h = NoopHost;
        assert_eq!(h.developer(), 0);
        assert!(!h.check_parm("-safegl"));
        assert!(h.parm_from_cmdline("-safegl").is_none());
        assert_eq!(h.window_handle(), 0);
        assert_eq!(h.cvar_get_int("gl_msaa", "4", "init", "help"), 0);
        assert_eq!(h.cvar_int("gl_msaa"), 0);
        assert_eq!(h.cvar_float("gl_msaa"), 0.0);
        h.cvar_set("gl_msaa", "4");
        h.cvar_set_float("gl_msaa", 4.0);
        h.cvar_full_set_readonly("gl_allow_mirrors", "0");
        assert!(!h.cvar_is_modified("gl_msaa"));
        h.cvar_clear_modified("gl_msaa");
        h.msg_dev(D_ERROR, "x".into());
        h.msg("x".into());
        assert!(!h.vid_set_mode());
        h.vid_destroy_window();
        h.nano_gl_init();
        h.wes_init();
        h.add_image_flag("IL_DDS_HARDWARE");

        // Todo-структуры на тех же дефолтах — без паник (раньше падали).
        let mut todo = TodoSdlGlBackend;
        assert!(todo.create_context(1).is_none());
        assert!(TodoGlBackend.get_string(GlStringName::Version).is_none());
        assert_eq!(TodoEngineHost.developer(), 0);
    }

    #[test]
    fn real_sdl_null_guards_and_slots() {
        let mut r = RealSdlGlBackend::new();
        // Без окна/контекста SDL не дёргается (ctypes-проверено:
        // dummy-драйвер на части вызовов сегфолтит):
        assert_eq!(r.create_context(0), None);
        assert!(r.make_current(0, 0).is_err());
        assert!(r.make_current(0xAA, 0).is_err());
        assert!(r.make_current(0, 0xBB).is_err());
        assert!(r.set_swap_interval(1).is_err()); // нет запомненного контекста
        r.delete_context(0);
        assert_eq!(r.current_context(), 0);
        let _ = r.get_error();
        assert_eq!(r.bits_per_pixel((32u32 << 8) | 0x04), 32);
        // Слоты pgl* — локальный стор адаптера (как Fake):
        assert!(r.function_slot("glClear").is_none());
        r.set_function_slot("glClear", Some(0x1234));
        assert_eq!(r.function_slot("glClear"), Some(0x1234));
        r.clear_function_slot("glClear");
        assert_eq!(r.function_slot("glClear"), None);
        #[cfg(not(target_os = "android"))]
        assert!(r.nano_gl_get_proc_address("glClear").is_none());
        // Маппинг SDL_GLattr сверен с SDL_video.h:
        assert_eq!(sdl_gl_attr_value(SdlGlAttr::RedSize), 0);
        assert_eq!(sdl_gl_attr_value(SdlGlAttr::DoubleBuffer), 5);
        assert_eq!(sdl_gl_attr_value(SdlGlAttr::DepthSize), 6);
        assert_eq!(sdl_gl_attr_value(SdlGlAttr::StencilSize), 7);
        assert_eq!(sdl_gl_attr_value(SdlGlAttr::MultisampleSamples), 14);
        assert_eq!(sdl_gl_attr_value(SdlGlAttr::AcceleratedVisual), 15);
        assert_eq!(sdl_gl_attr_value(SdlGlAttr::ContextMajorVersion), 17);
        assert_eq!(sdl_gl_attr_value(SdlGlAttr::ContextFlags), 20);
        assert_eq!(sdl_gl_attr_value(SdlGlAttr::ContextProfileMask), 21);
    }

    #[test]
    fn real_gl_resolution_and_pname_mapping() {
        // Core-символы libGL реально экспортируются (стиль B003):
        for name in [&b"glGetIntegerv\0"[..], &b"glGetFloatv\0"[..], &b"glGetString\0"[..], &b"glEnable\0"[..]] {
            assert!(!resolve_gl_symbol(name).is_null(), "libGL.so.1 не экспортирует {}", std::str::from_utf8(&name[..name.len() - 1]).unwrap());
        }
        let g = RealGlBackend::new();
        assert_eq!(g.has_debug_message_callback(), !resolve_gl_symbol(b"glDebugMessageCallbackARB\0").is_null());
        assert_eq!(g.has_debug_message_control(), !resolve_gl_symbol(b"glDebugMessageControlARB\0").is_null());
        assert!(!g.debug_callback_installed() && !g.debug_sync_enabled() && !g.debug_control_low_called());
        // Без контекста GL-вызовы не дёргаем (как SGIS-guard в B003) —
        // здесь только резолв и маппинги (glext.h/glcorearb.h):
        assert_eq!(gl_pname_value(GlPname::MaxTextureUnitsArb), 0x84E2);
        assert_eq!(gl_pname_value(GlPname::MaxTextureCoordsArb), 0x8871);
        assert_eq!(gl_pname_value(GlPname::MaxTexImageUnitsArb), 0x8872);
        assert_eq!(gl_pname_value(GlPname::MaxCubeMapTextureSizeArb), 0x851C);
        assert_eq!(gl_pname_value(GlPname::Max3dTextureSize), 0x8073);
        assert_eq!(gl_pname_value(GlPname::MaxTextureSize), 0x0D33);
        assert_eq!(gl_pname_value(GlPname::MaxRectangleTextureSizeNv), 0x84F8);
        assert_eq!(gl_pname_value(GlPname::MaxRectangleTextureSizeExt), 0x84F8);
        assert_eq!(gl_pname_value(GlPname::MaxTextureMaxAnisotropyExt), 0x84FF);
        assert_eq!(gl_pname_value(GlPname::MaxTextureLodBiasExt), 0x84FD);
        assert_eq!(gl_pname_value(GlPname::MaxVertexUniformComponentsArb), 0x8B4A);
        assert_eq!(gl_pname_value(GlPname::MaxVertexAttribsArb), 0x8869);
        assert_eq!(gl_string_name_value(GlStringName::Vendor), 0x1F00);
        assert_eq!(gl_string_name_value(GlStringName::Extensions), 0x1F03);
        assert_eq!(GL_DEBUG_OUTPUT_SYNCHRONOUS_ARB_VALUE, 0x8242);
        assert_eq!(GL_DEBUG_SEVERITY_LOW_ARB_VALUE, 0x9148);
    }

    #[test]
    fn real_debug_callback_collects_via_pure_formatter() {
        // Реальный extern "C" callback без GL-контекста: зовём напрямую,
        // пороги — gl_debug_output, стор — thread_local адаптера.
        let mut g = RealGlBackend::new();
        let msg = std::ffi::CString::new("boom").unwrap();
        g.set_debug_developer(3); // D_ERROR: ERROR проходит, при 0 — молчит
        unsafe {
            gl_debug_output_callback(0, GL_DEBUG_TYPE_ERROR_ARB_VALUE, 1, 0, -1, msg.as_ptr(), std::ptr::null_mut());
        }
        let lines = g.take_debug_messages();
        assert_eq!(lines, vec!["^1OpenGL Error:^7 boom\n".to_string()]);
        assert!(g.take_debug_messages().is_empty()); // drain опустошил
        g.set_debug_developer(0);
        unsafe {
            gl_debug_output_callback(0, GL_DEBUG_TYPE_ERROR_ARB_VALUE, 1, 0, -1, msg.as_ptr(), std::ptr::null_mut());
        }
        assert!(g.take_debug_messages().is_empty());
        // length >= 0: читаем ровно length байт (не NUL-terminated путь)
        g.set_debug_developer(6);
        unsafe {
            gl_debug_output_callback(0, GL_DEBUG_TYPE_OTHER_ARB_VALUE, 1, 0, 2, msg.as_ptr(), std::ptr::null_mut());
        }
        assert_eq!(g.take_debug_messages(), vec!["OpenGL: bo\n".to_string()]);
    }

    #[test]
    fn real_sdl_dummy_video_init_smoke() {
        // Headless-smoke: SDL_VIDEODRIVER=dummy, ТОЛЬКО init подсистемы
        // + stateless запросы, которые dummy не сегфолтит (ctypes:
        // GetCurrentDisplayMode rc=0, SetHint ок; GL-контекст dummy
        // не даст — не создаём). Недоступен драйвер — graceful Err.
        std::env::set_var("SDL_VIDEODRIVER", "dummy");
        let mut r = RealSdlGlBackend::new();
        match r.init_video() {
            Ok(()) => {
                assert!(r.video_ready());
                let mode = r.current_display_mode(0);
                assert!(mode.w > 0 && mode.h > 0, "dummy mode: {mode:?}");
                r.set_hint("SDL_VIDEO_X11_XRANDR", "1"); // не паника
                r.shutdown_video();
                assert!(!r.video_ready());
            }
            Err(_) => {
                assert!(!r.video_ready());
            }
        }
    }
}
