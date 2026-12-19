//! Порт `xash3d/engine/client/gl_dynamic.h` (446 строк) — динамически загружаемые
//! указатели на функции OpenGL 1.x и расширений (`pgl*`).
//!
//! В исходном заголовке нет структур, констант и тел функций: только
//! `extern`-объявления function-pointer'ов. `APIENTRY` смоделирован как
//! `extern "system"` (на Windows — stdcall, на Linux — обычный C-вызов).
//! Сами символы определены вне заголовка (загрузчик в gl_dynamic.c и т.п.),
//! поэтому здесь это `extern`-статики, а не локальная инициализация.

#![allow(non_camel_case_types, non_snake_case, dead_code)]

// --- dedup: локальные GL-типы (канон — gl.h/glext.h, заменить при дедупликации) ---
pub type GLenum = u32;
pub type GLfloat = f32;
pub type GLdouble = f64;
pub type GLvoid = core::ffi::c_void;
pub type GLboolean = u8; // unsigned char в gl.h
pub type GLbyte = i8;
pub type GLubyte = u8;
pub type GLshort = i16;
pub type GLushort = u16;
pub type GLint = core::ffi::c_int;
pub type GLuint = u32;
pub type GLsizei = i32;
pub type GLclampf = f32;
pub type GLclampd = f64;
pub type GLbitfield = u32;
pub type GLcharARB = core::ffi::c_char;
pub type GLhandleARB = u32;
pub type GLsizeiptrARB = isize;
pub type GLintptrARB = isize;

// Callback-тип из typedef в заголовке; используется в pglDebugMessageCallbackARB.
pub type pglDebugProcARB = extern "system" fn(source: GLenum, r#type: GLenum, id: GLuint, severity: GLenum, length: GLsizei, message: *const GLcharARB, userParam: *mut GLvoid);

extern "C" {
    /// (gl_dynamic.h:5)
    #[link_name = "pglGetError"]
    pub static mut pglGetError: Option<extern "system" fn() -> GLenum>;
    /// (gl_dynamic.h:6)
    #[link_name = "pglGetString"]
    pub static mut pglGetString: Option<extern "system" fn(name: GLenum) -> *const GLubyte>;
    /// (gl_dynamic.h:9)
    #[link_name = "pglAccum"]
    pub static mut pglAccum: Option<extern "system" fn(op: GLenum, value: GLfloat)>;
    /// (gl_dynamic.h:10)
    #[link_name = "pglAlphaFunc"]
    pub static mut pglAlphaFunc: Option<extern "system" fn(func: GLenum, r#ref: GLclampf)>;
    /// (gl_dynamic.h:11)
    #[link_name = "pglArrayElement"]
    pub static mut pglArrayElement: Option<extern "system" fn(i: GLint)>;
    /// (gl_dynamic.h:12)
    #[link_name = "pglBegin"]
    pub static mut pglBegin: Option<extern "system" fn(mode: GLenum)>;
    /// (gl_dynamic.h:13)
    #[link_name = "pglBindTexture"]
    pub static mut pglBindTexture: Option<extern "system" fn(target: GLenum, texture: GLuint)>;
    /// (gl_dynamic.h:14)
    #[link_name = "pglBitmap"]
    pub static mut pglBitmap: Option<extern "system" fn(width: GLsizei, height: GLsizei, xorig: GLfloat, yorig: GLfloat, xmove: GLfloat, ymove: GLfloat, bitmap: *const GLubyte)>;
    /// (gl_dynamic.h:15)
    #[link_name = "pglBlendFunc"]
    pub static mut pglBlendFunc: Option<extern "system" fn(sfactor: GLenum, dfactor: GLenum)>;
    /// (gl_dynamic.h:16)
    #[link_name = "pglCallList"]
    pub static mut pglCallList: Option<extern "system" fn(list: GLuint)>;
    /// (gl_dynamic.h:17)
    #[link_name = "pglCallLists"]
    pub static mut pglCallLists: Option<extern "system" fn(n: GLsizei, r#type: GLenum, lists: *const GLvoid)>;
    /// (gl_dynamic.h:18)
    #[link_name = "pglClear"]
    pub static mut pglClear: Option<extern "system" fn(mask: GLbitfield)>;
    /// (gl_dynamic.h:19)
    #[link_name = "pglClearAccum"]
    pub static mut pglClearAccum: Option<extern "system" fn(red: GLfloat, green: GLfloat, blue: GLfloat, alpha: GLfloat)>;
    /// (gl_dynamic.h:20)
    #[link_name = "pglClearColor"]
    pub static mut pglClearColor: Option<extern "system" fn(red: GLclampf, green: GLclampf, blue: GLclampf, alpha: GLclampf)>;
    /// (gl_dynamic.h:21)
    #[link_name = "pglClearDepth"]
    pub static mut pglClearDepth: Option<extern "system" fn(depth: GLclampd)>;
    /// (gl_dynamic.h:22)
    #[link_name = "pglClearIndex"]
    pub static mut pglClearIndex: Option<extern "system" fn(c: GLfloat)>;
    /// (gl_dynamic.h:23)
    #[link_name = "pglClearStencil"]
    pub static mut pglClearStencil: Option<extern "system" fn(s: GLint)>;
    /// (gl_dynamic.h:24)
    #[link_name = "pglIsEnabled"]
    pub static mut pglIsEnabled: Option<extern "system" fn(cap: GLenum) -> GLboolean>;
    /// (gl_dynamic.h:25)
    #[link_name = "pglIsList"]
    pub static mut pglIsList: Option<extern "system" fn(list: GLuint) -> GLboolean>;
    /// (gl_dynamic.h:26)
    #[link_name = "pglIsTexture"]
    pub static mut pglIsTexture: Option<extern "system" fn(texture: GLuint) -> GLboolean>;
    /// (gl_dynamic.h:27)
    #[link_name = "pglClipPlane"]
    pub static mut pglClipPlane: Option<extern "system" fn(plane: GLenum, equation: *const GLdouble)>;
    /// (gl_dynamic.h:28)
    #[link_name = "pglColor3b"]
    pub static mut pglColor3b: Option<extern "system" fn(red: GLbyte, green: GLbyte, blue: GLbyte)>;
    /// (gl_dynamic.h:29)
    #[link_name = "pglColor3bv"]
    pub static mut pglColor3bv: Option<extern "system" fn(v: *const GLbyte)>;
    /// (gl_dynamic.h:30)
    #[link_name = "pglColor3d"]
    pub static mut pglColor3d: Option<extern "system" fn(red: GLdouble, green: GLdouble, blue: GLdouble)>;
    /// (gl_dynamic.h:31)
    #[link_name = "pglColor3dv"]
    pub static mut pglColor3dv: Option<extern "system" fn(v: *const GLdouble)>;
    /// (gl_dynamic.h:32)
    #[link_name = "pglColor3f"]
    pub static mut pglColor3f: Option<extern "system" fn(red: GLfloat, green: GLfloat, blue: GLfloat)>;
    /// (gl_dynamic.h:33)
    #[link_name = "pglColor3fv"]
    pub static mut pglColor3fv: Option<extern "system" fn(v: *const GLfloat)>;
    /// (gl_dynamic.h:34)
    #[link_name = "pglColor3i"]
    pub static mut pglColor3i: Option<extern "system" fn(red: GLint, green: GLint, blue: GLint)>;
    /// (gl_dynamic.h:35)
    #[link_name = "pglColor3iv"]
    pub static mut pglColor3iv: Option<extern "system" fn(v: *const GLint)>;
    /// (gl_dynamic.h:36)
    #[link_name = "pglColor3s"]
    pub static mut pglColor3s: Option<extern "system" fn(red: GLshort, green: GLshort, blue: GLshort)>;
    /// (gl_dynamic.h:37)
    #[link_name = "pglColor3sv"]
    pub static mut pglColor3sv: Option<extern "system" fn(v: *const GLshort)>;
    /// (gl_dynamic.h:38)
    #[link_name = "pglColor3ub"]
    pub static mut pglColor3ub: Option<extern "system" fn(red: GLubyte, green: GLubyte, blue: GLubyte)>;
    /// (gl_dynamic.h:39)
    #[link_name = "pglColor3ubv"]
    pub static mut pglColor3ubv: Option<extern "system" fn(v: *const GLubyte)>;
    /// (gl_dynamic.h:40)
    #[link_name = "pglColor3ui"]
    pub static mut pglColor3ui: Option<extern "system" fn(red: GLuint, green: GLuint, blue: GLuint)>;
    /// (gl_dynamic.h:41)
    #[link_name = "pglColor3uiv"]
    pub static mut pglColor3uiv: Option<extern "system" fn(v: *const GLuint)>;
    /// (gl_dynamic.h:42)
    #[link_name = "pglColor3us"]
    pub static mut pglColor3us: Option<extern "system" fn(red: GLushort, green: GLushort, blue: GLushort)>;
    /// (gl_dynamic.h:43)
    #[link_name = "pglColor3usv"]
    pub static mut pglColor3usv: Option<extern "system" fn(v: *const GLushort)>;
    /// (gl_dynamic.h:44)
    #[link_name = "pglColor4b"]
    pub static mut pglColor4b: Option<extern "system" fn(red: GLbyte, green: GLbyte, blue: GLbyte, alpha: GLbyte)>;
    /// (gl_dynamic.h:45)
    #[link_name = "pglColor4bv"]
    pub static mut pglColor4bv: Option<extern "system" fn(v: *const GLbyte)>;
    /// (gl_dynamic.h:46)
    #[link_name = "pglColor4d"]
    pub static mut pglColor4d: Option<extern "system" fn(red: GLdouble, green: GLdouble, blue: GLdouble, alpha: GLdouble)>;
    /// (gl_dynamic.h:47)
    #[link_name = "pglColor4dv"]
    pub static mut pglColor4dv: Option<extern "system" fn(v: *const GLdouble)>;
    /// (gl_dynamic.h:48)
    #[link_name = "pglColor4f"]
    pub static mut pglColor4f: Option<extern "system" fn(red: GLfloat, green: GLfloat, blue: GLfloat, alpha: GLfloat)>;
    /// (gl_dynamic.h:49)
    #[link_name = "pglColor4fv"]
    pub static mut pglColor4fv: Option<extern "system" fn(v: *const GLfloat)>;
    /// (gl_dynamic.h:50)
    #[link_name = "pglColor4i"]
    pub static mut pglColor4i: Option<extern "system" fn(red: GLint, green: GLint, blue: GLint, alpha: GLint)>;
    /// (gl_dynamic.h:51)
    #[link_name = "pglColor4iv"]
    pub static mut pglColor4iv: Option<extern "system" fn(v: *const GLint)>;
    /// (gl_dynamic.h:52)
    #[link_name = "pglColor4s"]
    pub static mut pglColor4s: Option<extern "system" fn(red: GLshort, green: GLshort, blue: GLshort, alpha: GLshort)>;
    /// (gl_dynamic.h:53)
    #[link_name = "pglColor4sv"]
    pub static mut pglColor4sv: Option<extern "system" fn(v: *const GLshort)>;
    /// (gl_dynamic.h:54)
    #[link_name = "pglColor4ub"]
    pub static mut pglColor4ub: Option<extern "system" fn(red: GLubyte, green: GLubyte, blue: GLubyte, alpha: GLubyte)>;
    /// (gl_dynamic.h:55)
    #[link_name = "pglColor4ubv"]
    pub static mut pglColor4ubv: Option<extern "system" fn(v: *const GLubyte)>;
    /// (gl_dynamic.h:56)
    #[link_name = "pglColor4ui"]
    pub static mut pglColor4ui: Option<extern "system" fn(red: GLuint, green: GLuint, blue: GLuint, alpha: GLuint)>;
    /// (gl_dynamic.h:57)
    #[link_name = "pglColor4uiv"]
    pub static mut pglColor4uiv: Option<extern "system" fn(v: *const GLuint)>;
    /// (gl_dynamic.h:58)
    #[link_name = "pglColor4us"]
    pub static mut pglColor4us: Option<extern "system" fn(red: GLushort, green: GLushort, blue: GLushort, alpha: GLushort)>;
    /// (gl_dynamic.h:59)
    #[link_name = "pglColor4usv"]
    pub static mut pglColor4usv: Option<extern "system" fn(v: *const GLushort)>;
    /// (gl_dynamic.h:60)
    #[link_name = "pglColorMask"]
    pub static mut pglColorMask: Option<extern "system" fn(red: GLboolean, green: GLboolean, blue: GLboolean, alpha: GLboolean)>;
    /// (gl_dynamic.h:61)
    #[link_name = "pglColorMaterial"]
    pub static mut pglColorMaterial: Option<extern "system" fn(face: GLenum, mode: GLenum)>;
    /// (gl_dynamic.h:62)
    #[link_name = "pglColorPointer"]
    pub static mut pglColorPointer: Option<extern "system" fn(size: GLint, r#type: GLenum, stride: GLsizei, pointer: *const GLvoid)>;
    /// (gl_dynamic.h:63)
    #[link_name = "pglCopyPixels"]
    pub static mut pglCopyPixels: Option<extern "system" fn(x: GLint, y: GLint, width: GLsizei, height: GLsizei, r#type: GLenum)>;
    /// (gl_dynamic.h:64)
    #[link_name = "pglCopyTexImage1D"]
    pub static mut pglCopyTexImage1D: Option<extern "system" fn(target: GLenum, level: GLint, internalFormat: GLenum, x: GLint, y: GLint, width: GLsizei, border: GLint)>;
    /// (gl_dynamic.h:65)
    #[link_name = "pglCopyTexImage2D"]
    pub static mut pglCopyTexImage2D: Option<extern "system" fn(target: GLenum, level: GLint, internalFormat: GLenum, x: GLint, y: GLint, width: GLsizei, height: GLsizei, border: GLint)>;
    /// (gl_dynamic.h:66)
    #[link_name = "pglCopyTexSubImage1D"]
    pub static mut pglCopyTexSubImage1D: Option<extern "system" fn(target: GLenum, level: GLint, xoffset: GLint, x: GLint, y: GLint, width: GLsizei)>;
    /// (gl_dynamic.h:67)
    #[link_name = "pglCopyTexSubImage2D"]
    pub static mut pglCopyTexSubImage2D: Option<extern "system" fn(target: GLenum, level: GLint, xoffset: GLint, yoffset: GLint, x: GLint, y: GLint, width: GLsizei, height: GLsizei)>;
    /// (gl_dynamic.h:68)
    #[link_name = "pglCullFace"]
    pub static mut pglCullFace: Option<extern "system" fn(mode: GLenum)>;
    /// (gl_dynamic.h:69)
    #[link_name = "pglDeleteLists"]
    pub static mut pglDeleteLists: Option<extern "system" fn(list: GLuint, range: GLsizei)>;
    /// (gl_dynamic.h:70)
    #[link_name = "pglDeleteTextures"]
    pub static mut pglDeleteTextures: Option<extern "system" fn(n: GLsizei, textures: *const GLuint)>;
    /// (gl_dynamic.h:71)
    #[link_name = "pglDepthFunc"]
    pub static mut pglDepthFunc: Option<extern "system" fn(func: GLenum)>;
    /// (gl_dynamic.h:72)
    #[link_name = "pglDepthMask"]
    pub static mut pglDepthMask: Option<extern "system" fn(flag: GLboolean)>;
    /// (gl_dynamic.h:73)
    #[link_name = "pglDepthRange"]
    pub static mut pglDepthRange: Option<extern "system" fn(zNear: GLclampd, zFar: GLclampd)>;
    /// (gl_dynamic.h:74)
    #[link_name = "pglDisable"]
    pub static mut pglDisable: Option<extern "system" fn(cap: GLenum)>;
    /// (gl_dynamic.h:75)
    #[link_name = "pglDisableClientState"]
    pub static mut pglDisableClientState: Option<extern "system" fn(array: GLenum)>;
    /// (gl_dynamic.h:76)
    #[link_name = "pglDrawArrays"]
    pub static mut pglDrawArrays: Option<extern "system" fn(mode: GLenum, first: GLint, count: GLsizei)>;
    /// (gl_dynamic.h:77)
    #[link_name = "pglDrawBuffer"]
    pub static mut pglDrawBuffer: Option<extern "system" fn(mode: GLenum)>;
    /// (gl_dynamic.h:78)
    #[link_name = "pglDrawElements"]
    pub static mut pglDrawElements: Option<extern "system" fn(mode: GLenum, count: GLsizei, r#type: GLenum, indices: *const GLvoid)>;
    /// (gl_dynamic.h:79)
    #[link_name = "pglDrawPixels"]
    pub static mut pglDrawPixels: Option<extern "system" fn(width: GLsizei, height: GLsizei, format: GLenum, r#type: GLenum, pixels: *const GLvoid)>;
    /// (gl_dynamic.h:80)
    #[link_name = "pglEdgeFlag"]
    pub static mut pglEdgeFlag: Option<extern "system" fn(flag: GLboolean)>;
    /// (gl_dynamic.h:81)
    #[link_name = "pglEdgeFlagPointer"]
    pub static mut pglEdgeFlagPointer: Option<extern "system" fn(stride: GLsizei, pointer: *const GLvoid)>;
    /// (gl_dynamic.h:82)
    #[link_name = "pglEdgeFlagv"]
    pub static mut pglEdgeFlagv: Option<extern "system" fn(flag: *const GLboolean)>;
    /// (gl_dynamic.h:83)
    #[link_name = "pglEnable"]
    pub static mut pglEnable: Option<extern "system" fn(cap: GLenum)>;
    /// (gl_dynamic.h:84)
    #[link_name = "pglEnableClientState"]
    pub static mut pglEnableClientState: Option<extern "system" fn(array: GLenum)>;
    /// (gl_dynamic.h:85)
    #[link_name = "pglEnd"]
    pub static mut pglEnd: Option<extern "system" fn()>;
    /// (gl_dynamic.h:86)
    #[link_name = "pglEndList"]
    pub static mut pglEndList: Option<extern "system" fn()>;
    /// (gl_dynamic.h:87)
    #[link_name = "pglEvalCoord1d"]
    pub static mut pglEvalCoord1d: Option<extern "system" fn(u: GLdouble)>;
    /// (gl_dynamic.h:88)
    #[link_name = "pglEvalCoord1dv"]
    pub static mut pglEvalCoord1dv: Option<extern "system" fn(u: *const GLdouble)>;
    /// (gl_dynamic.h:89)
    #[link_name = "pglEvalCoord1f"]
    pub static mut pglEvalCoord1f: Option<extern "system" fn(u: GLfloat)>;
    /// (gl_dynamic.h:90)
    #[link_name = "pglEvalCoord1fv"]
    pub static mut pglEvalCoord1fv: Option<extern "system" fn(u: *const GLfloat)>;
    /// (gl_dynamic.h:91)
    #[link_name = "pglEvalCoord2d"]
    pub static mut pglEvalCoord2d: Option<extern "system" fn(u: GLdouble, v: GLdouble)>;
    /// (gl_dynamic.h:92)
    #[link_name = "pglEvalCoord2dv"]
    pub static mut pglEvalCoord2dv: Option<extern "system" fn(u: *const GLdouble)>;
    /// (gl_dynamic.h:93)
    #[link_name = "pglEvalCoord2f"]
    pub static mut pglEvalCoord2f: Option<extern "system" fn(u: GLfloat, v: GLfloat)>;
    /// (gl_dynamic.h:94)
    #[link_name = "pglEvalCoord2fv"]
    pub static mut pglEvalCoord2fv: Option<extern "system" fn(u: *const GLfloat)>;
    /// (gl_dynamic.h:95)
    #[link_name = "pglEvalMesh1"]
    pub static mut pglEvalMesh1: Option<extern "system" fn(mode: GLenum, i1: GLint, i2: GLint)>;
    /// (gl_dynamic.h:96)
    #[link_name = "pglEvalMesh2"]
    pub static mut pglEvalMesh2: Option<extern "system" fn(mode: GLenum, i1: GLint, i2: GLint, j1: GLint, j2: GLint)>;
    /// (gl_dynamic.h:97)
    #[link_name = "pglEvalPoint1"]
    pub static mut pglEvalPoint1: Option<extern "system" fn(i: GLint)>;
    /// (gl_dynamic.h:98)
    #[link_name = "pglEvalPoint2"]
    pub static mut pglEvalPoint2: Option<extern "system" fn(i: GLint, j: GLint)>;
    /// (gl_dynamic.h:99)
    #[link_name = "pglFeedbackBuffer"]
    pub static mut pglFeedbackBuffer: Option<extern "system" fn(size: GLsizei, r#type: GLenum, buffer: *mut GLfloat)>;
    /// (gl_dynamic.h:100)
    #[link_name = "pglFinish"]
    pub static mut pglFinish: Option<extern "system" fn()>;
    /// (gl_dynamic.h:101)
    #[link_name = "pglFlush"]
    pub static mut pglFlush: Option<extern "system" fn()>;
    /// (gl_dynamic.h:102)
    #[link_name = "pglFogf"]
    pub static mut pglFogf: Option<extern "system" fn(pname: GLenum, param: GLfloat)>;
    /// (gl_dynamic.h:103)
    #[link_name = "pglFogfv"]
    pub static mut pglFogfv: Option<extern "system" fn(pname: GLenum, params: *const GLfloat)>;
    /// (gl_dynamic.h:104)
    #[link_name = "pglFogi"]
    pub static mut pglFogi: Option<extern "system" fn(pname: GLenum, param: GLint)>;
    /// (gl_dynamic.h:105)
    #[link_name = "pglFogiv"]
    pub static mut pglFogiv: Option<extern "system" fn(pname: GLenum, params: *const GLint)>;
    /// (gl_dynamic.h:106)
    #[link_name = "pglFrontFace"]
    pub static mut pglFrontFace: Option<extern "system" fn(mode: GLenum)>;
    /// (gl_dynamic.h:107)
    #[link_name = "pglFrustum"]
    pub static mut pglFrustum: Option<extern "system" fn(left: GLdouble, right: GLdouble, bottom: GLdouble, top: GLdouble, zNear: GLdouble, zFar: GLdouble)>;
    /// (gl_dynamic.h:108)
    #[link_name = "pglGenTextures"]
    pub static mut pglGenTextures: Option<extern "system" fn(n: GLsizei, textures: *mut GLuint)>;
    /// (gl_dynamic.h:109)
    #[link_name = "pglGetBooleanv"]
    pub static mut pglGetBooleanv: Option<extern "system" fn(pname: GLenum, params: *mut GLboolean)>;
    /// (gl_dynamic.h:110)
    #[link_name = "pglGetClipPlane"]
    pub static mut pglGetClipPlane: Option<extern "system" fn(plane: GLenum, equation: *mut GLdouble)>;
    /// (gl_dynamic.h:111)
    #[link_name = "pglGetDoublev"]
    pub static mut pglGetDoublev: Option<extern "system" fn(pname: GLenum, params: *mut GLdouble)>;
    /// (gl_dynamic.h:112)
    #[link_name = "pglGetFloatv"]
    pub static mut pglGetFloatv: Option<extern "system" fn(pname: GLenum, params: *mut GLfloat)>;
    /// (gl_dynamic.h:113)
    #[link_name = "pglGetIntegerv"]
    pub static mut pglGetIntegerv: Option<extern "system" fn(pname: GLenum, params: *mut GLint)>;
    /// (gl_dynamic.h:114)
    #[link_name = "pglGetLightfv"]
    pub static mut pglGetLightfv: Option<extern "system" fn(light: GLenum, pname: GLenum, params: *mut GLfloat)>;
    /// (gl_dynamic.h:115)
    #[link_name = "pglGetLightiv"]
    pub static mut pglGetLightiv: Option<extern "system" fn(light: GLenum, pname: GLenum, params: *mut GLint)>;
    /// (gl_dynamic.h:116)
    #[link_name = "pglGetMapdv"]
    pub static mut pglGetMapdv: Option<extern "system" fn(target: GLenum, query: GLenum, v: *mut GLdouble)>;
    /// (gl_dynamic.h:117)
    #[link_name = "pglGetMapfv"]
    pub static mut pglGetMapfv: Option<extern "system" fn(target: GLenum, query: GLenum, v: *mut GLfloat)>;
    /// (gl_dynamic.h:118)
    #[link_name = "pglGetMapiv"]
    pub static mut pglGetMapiv: Option<extern "system" fn(target: GLenum, query: GLenum, v: *mut GLint)>;
    /// (gl_dynamic.h:119)
    #[link_name = "pglGetMaterialfv"]
    pub static mut pglGetMaterialfv: Option<extern "system" fn(face: GLenum, pname: GLenum, params: *mut GLfloat)>;
    /// (gl_dynamic.h:120)
    #[link_name = "pglGetMaterialiv"]
    pub static mut pglGetMaterialiv: Option<extern "system" fn(face: GLenum, pname: GLenum, params: *mut GLint)>;
    /// (gl_dynamic.h:121)
    #[link_name = "pglGetPixelMapfv"]
    pub static mut pglGetPixelMapfv: Option<extern "system" fn(map: GLenum, values: *mut GLfloat)>;
    /// (gl_dynamic.h:122)
    #[link_name = "pglGetPixelMapuiv"]
    pub static mut pglGetPixelMapuiv: Option<extern "system" fn(map: GLenum, values: *mut GLuint)>;
    /// (gl_dynamic.h:123)
    #[link_name = "pglGetPixelMapusv"]
    pub static mut pglGetPixelMapusv: Option<extern "system" fn(map: GLenum, values: *mut GLushort)>;
    /// (gl_dynamic.h:124)
    #[link_name = "pglGetPointerv"]
    pub static mut pglGetPointerv: Option<extern "system" fn(pname: GLenum, params: *mut *mut GLvoid)>;
    /// (gl_dynamic.h:125)
    #[link_name = "pglGetPolygonStipple"]
    pub static mut pglGetPolygonStipple: Option<extern "system" fn(mask: *mut GLubyte)>;
    /// (gl_dynamic.h:126)
    #[link_name = "pglGetTexEnvfv"]
    pub static mut pglGetTexEnvfv: Option<extern "system" fn(target: GLenum, pname: GLenum, params: *mut GLfloat)>;
    /// (gl_dynamic.h:127)
    #[link_name = "pglGetTexEnviv"]
    pub static mut pglGetTexEnviv: Option<extern "system" fn(target: GLenum, pname: GLenum, params: *mut GLint)>;
    /// (gl_dynamic.h:128)
    #[link_name = "pglGetTexGendv"]
    pub static mut pglGetTexGendv: Option<extern "system" fn(coord: GLenum, pname: GLenum, params: *mut GLdouble)>;
    /// (gl_dynamic.h:129)
    #[link_name = "pglGetTexGenfv"]
    pub static mut pglGetTexGenfv: Option<extern "system" fn(coord: GLenum, pname: GLenum, params: *mut GLfloat)>;
    /// (gl_dynamic.h:130)
    #[link_name = "pglGetTexGeniv"]
    pub static mut pglGetTexGeniv: Option<extern "system" fn(coord: GLenum, pname: GLenum, params: *mut GLint)>;
    /// (gl_dynamic.h:131)
    #[link_name = "pglGetTexImage"]
    pub static mut pglGetTexImage: Option<extern "system" fn(target: GLenum, level: GLint, format: GLenum, r#type: GLenum, pixels: *mut GLvoid)>;
    /// (gl_dynamic.h:132)
    #[link_name = "pglGetTexLevelParameterfv"]
    pub static mut pglGetTexLevelParameterfv: Option<extern "system" fn(target: GLenum, level: GLint, pname: GLenum, params: *mut GLfloat)>;
    /// (gl_dynamic.h:133)
    #[link_name = "pglGetTexLevelParameteriv"]
    pub static mut pglGetTexLevelParameteriv: Option<extern "system" fn(target: GLenum, level: GLint, pname: GLenum, params: *mut GLint)>;
    /// (gl_dynamic.h:134)
    #[link_name = "pglGetTexParameterfv"]
    pub static mut pglGetTexParameterfv: Option<extern "system" fn(target: GLenum, pname: GLenum, params: *mut GLfloat)>;
    /// (gl_dynamic.h:135)
    #[link_name = "pglGetTexParameteriv"]
    pub static mut pglGetTexParameteriv: Option<extern "system" fn(target: GLenum, pname: GLenum, params: *mut GLint)>;
    /// (gl_dynamic.h:136)
    #[link_name = "pglHint"]
    pub static mut pglHint: Option<extern "system" fn(target: GLenum, mode: GLenum)>;
    /// (gl_dynamic.h:137)
    #[link_name = "pglIndexMask"]
    pub static mut pglIndexMask: Option<extern "system" fn(mask: GLuint)>;
    /// (gl_dynamic.h:138)
    #[link_name = "pglIndexPointer"]
    pub static mut pglIndexPointer: Option<extern "system" fn(r#type: GLenum, stride: GLsizei, pointer: *const GLvoid)>;
    /// (gl_dynamic.h:139)
    #[link_name = "pglIndexd"]
    pub static mut pglIndexd: Option<extern "system" fn(c: GLdouble)>;
    /// (gl_dynamic.h:140)
    #[link_name = "pglIndexdv"]
    pub static mut pglIndexdv: Option<extern "system" fn(c: *const GLdouble)>;
    /// (gl_dynamic.h:141)
    #[link_name = "pglIndexf"]
    pub static mut pglIndexf: Option<extern "system" fn(c: GLfloat)>;
    /// (gl_dynamic.h:142)
    #[link_name = "pglIndexfv"]
    pub static mut pglIndexfv: Option<extern "system" fn(c: *const GLfloat)>;
    /// (gl_dynamic.h:143)
    #[link_name = "pglIndexi"]
    pub static mut pglIndexi: Option<extern "system" fn(c: GLint)>;
    /// (gl_dynamic.h:144)
    #[link_name = "pglIndexiv"]
    pub static mut pglIndexiv: Option<extern "system" fn(c: *const GLint)>;
    /// (gl_dynamic.h:145)
    #[link_name = "pglIndexs"]
    pub static mut pglIndexs: Option<extern "system" fn(c: GLshort)>;
    /// (gl_dynamic.h:146)
    #[link_name = "pglIndexsv"]
    pub static mut pglIndexsv: Option<extern "system" fn(c: *const GLshort)>;
    /// (gl_dynamic.h:147)
    #[link_name = "pglIndexub"]
    pub static mut pglIndexub: Option<extern "system" fn(c: GLubyte)>;
    /// (gl_dynamic.h:148)
    #[link_name = "pglIndexubv"]
    pub static mut pglIndexubv: Option<extern "system" fn(c: *const GLubyte)>;
    /// (gl_dynamic.h:149)
    #[link_name = "pglInitNames"]
    pub static mut pglInitNames: Option<extern "system" fn()>;
    /// (gl_dynamic.h:150)
    #[link_name = "pglInterleavedArrays"]
    pub static mut pglInterleavedArrays: Option<extern "system" fn(format: GLenum, stride: GLsizei, pointer: *const GLvoid)>;
    /// (gl_dynamic.h:151)
    #[link_name = "pglLightModelf"]
    pub static mut pglLightModelf: Option<extern "system" fn(pname: GLenum, param: GLfloat)>;
    /// (gl_dynamic.h:152)
    #[link_name = "pglLightModelfv"]
    pub static mut pglLightModelfv: Option<extern "system" fn(pname: GLenum, params: *const GLfloat)>;
    /// (gl_dynamic.h:153)
    #[link_name = "pglLightModeli"]
    pub static mut pglLightModeli: Option<extern "system" fn(pname: GLenum, param: GLint)>;
    /// (gl_dynamic.h:154)
    #[link_name = "pglLightModeliv"]
    pub static mut pglLightModeliv: Option<extern "system" fn(pname: GLenum, params: *const GLint)>;
    /// (gl_dynamic.h:155)
    #[link_name = "pglLightf"]
    pub static mut pglLightf: Option<extern "system" fn(light: GLenum, pname: GLenum, param: GLfloat)>;
    /// (gl_dynamic.h:156)
    #[link_name = "pglLightfv"]
    pub static mut pglLightfv: Option<extern "system" fn(light: GLenum, pname: GLenum, params: *const GLfloat)>;
    /// (gl_dynamic.h:157)
    #[link_name = "pglLighti"]
    pub static mut pglLighti: Option<extern "system" fn(light: GLenum, pname: GLenum, param: GLint)>;
    /// (gl_dynamic.h:158)
    #[link_name = "pglLightiv"]
    pub static mut pglLightiv: Option<extern "system" fn(light: GLenum, pname: GLenum, params: *const GLint)>;
    /// (gl_dynamic.h:159)
    #[link_name = "pglLineStipple"]
    pub static mut pglLineStipple: Option<extern "system" fn(factor: GLint, pattern: GLushort)>;
    /// (gl_dynamic.h:160)
    #[link_name = "pglLineWidth"]
    pub static mut pglLineWidth: Option<extern "system" fn(width: GLfloat)>;
    /// (gl_dynamic.h:161)
    #[link_name = "pglListBase"]
    pub static mut pglListBase: Option<extern "system" fn(base: GLuint)>;
    /// (gl_dynamic.h:162)
    #[link_name = "pglLoadIdentity"]
    pub static mut pglLoadIdentity: Option<extern "system" fn()>;
    /// (gl_dynamic.h:163)
    #[link_name = "pglLoadMatrixd"]
    pub static mut pglLoadMatrixd: Option<extern "system" fn(m: *const GLdouble)>;
    /// (gl_dynamic.h:164)
    #[link_name = "pglLoadMatrixf"]
    pub static mut pglLoadMatrixf: Option<extern "system" fn(m: *const GLfloat)>;
    /// (gl_dynamic.h:165)
    #[link_name = "pglLoadName"]
    pub static mut pglLoadName: Option<extern "system" fn(name: GLuint)>;
    /// (gl_dynamic.h:166)
    #[link_name = "pglLogicOp"]
    pub static mut pglLogicOp: Option<extern "system" fn(opcode: GLenum)>;
    /// (gl_dynamic.h:167)
    #[link_name = "pglMap1d"]
    pub static mut pglMap1d: Option<extern "system" fn(target: GLenum, u1: GLdouble, u2: GLdouble, stride: GLint, order: GLint, points: *const GLdouble)>;
    /// (gl_dynamic.h:168)
    #[link_name = "pglMap1f"]
    pub static mut pglMap1f: Option<extern "system" fn(target: GLenum, u1: GLfloat, u2: GLfloat, stride: GLint, order: GLint, points: *const GLfloat)>;
    /// (gl_dynamic.h:169)
    #[link_name = "pglMap2d"]
    pub static mut pglMap2d: Option<extern "system" fn(target: GLenum, u1: GLdouble, u2: GLdouble, ustride: GLint, uorder: GLint, v1: GLdouble, v2: GLdouble, vstride: GLint, vorder: GLint, points: *const GLdouble)>;
    /// (gl_dynamic.h:170)
    #[link_name = "pglMap2f"]
    pub static mut pglMap2f: Option<extern "system" fn(target: GLenum, u1: GLfloat, u2: GLfloat, ustride: GLint, uorder: GLint, v1: GLfloat, v2: GLfloat, vstride: GLint, vorder: GLint, points: *const GLfloat)>;
    /// (gl_dynamic.h:171)
    #[link_name = "pglMapGrid1d"]
    pub static mut pglMapGrid1d: Option<extern "system" fn(un: GLint, u1: GLdouble, u2: GLdouble)>;
    /// (gl_dynamic.h:172)
    #[link_name = "pglMapGrid1f"]
    pub static mut pglMapGrid1f: Option<extern "system" fn(un: GLint, u1: GLfloat, u2: GLfloat)>;
    /// (gl_dynamic.h:173)
    #[link_name = "pglMapGrid2d"]
    pub static mut pglMapGrid2d: Option<extern "system" fn(un: GLint, u1: GLdouble, u2: GLdouble, vn: GLint, v1: GLdouble, v2: GLdouble)>;
    /// (gl_dynamic.h:174)
    #[link_name = "pglMapGrid2f"]
    pub static mut pglMapGrid2f: Option<extern "system" fn(un: GLint, u1: GLfloat, u2: GLfloat, vn: GLint, v1: GLfloat, v2: GLfloat)>;
    /// (gl_dynamic.h:175)
    #[link_name = "pglMaterialf"]
    pub static mut pglMaterialf: Option<extern "system" fn(face: GLenum, pname: GLenum, param: GLfloat)>;
    /// (gl_dynamic.h:176)
    #[link_name = "pglMaterialfv"]
    pub static mut pglMaterialfv: Option<extern "system" fn(face: GLenum, pname: GLenum, params: *const GLfloat)>;
    /// (gl_dynamic.h:177)
    #[link_name = "pglMateriali"]
    pub static mut pglMateriali: Option<extern "system" fn(face: GLenum, pname: GLenum, param: GLint)>;
    /// (gl_dynamic.h:178)
    #[link_name = "pglMaterialiv"]
    pub static mut pglMaterialiv: Option<extern "system" fn(face: GLenum, pname: GLenum, params: *const GLint)>;
    /// (gl_dynamic.h:179)
    #[link_name = "pglMatrixMode"]
    pub static mut pglMatrixMode: Option<extern "system" fn(mode: GLenum)>;
    /// (gl_dynamic.h:180)
    #[link_name = "pglMultMatrixd"]
    pub static mut pglMultMatrixd: Option<extern "system" fn(m: *const GLdouble)>;
    /// (gl_dynamic.h:181)
    #[link_name = "pglMultMatrixf"]
    pub static mut pglMultMatrixf: Option<extern "system" fn(m: *const GLfloat)>;
    /// (gl_dynamic.h:182)
    #[link_name = "pglNewList"]
    pub static mut pglNewList: Option<extern "system" fn(list: GLuint, mode: GLenum)>;
    /// (gl_dynamic.h:183)
    #[link_name = "pglNormal3b"]
    pub static mut pglNormal3b: Option<extern "system" fn(nx: GLbyte, ny: GLbyte, nz: GLbyte)>;
    /// (gl_dynamic.h:184)
    #[link_name = "pglNormal3bv"]
    pub static mut pglNormal3bv: Option<extern "system" fn(v: *const GLbyte)>;
    /// (gl_dynamic.h:185)
    #[link_name = "pglNormal3d"]
    pub static mut pglNormal3d: Option<extern "system" fn(nx: GLdouble, ny: GLdouble, nz: GLdouble)>;
    /// (gl_dynamic.h:186)
    #[link_name = "pglNormal3dv"]
    pub static mut pglNormal3dv: Option<extern "system" fn(v: *const GLdouble)>;
    /// (gl_dynamic.h:187)
    #[link_name = "pglNormal3f"]
    pub static mut pglNormal3f: Option<extern "system" fn(nx: GLfloat, ny: GLfloat, nz: GLfloat)>;
    /// (gl_dynamic.h:188)
    #[link_name = "pglNormal3fv"]
    pub static mut pglNormal3fv: Option<extern "system" fn(v: *const GLfloat)>;
    /// (gl_dynamic.h:189)
    #[link_name = "pglNormal3i"]
    pub static mut pglNormal3i: Option<extern "system" fn(nx: GLint, ny: GLint, nz: GLint)>;
    /// (gl_dynamic.h:190)
    #[link_name = "pglNormal3iv"]
    pub static mut pglNormal3iv: Option<extern "system" fn(v: *const GLint)>;
    /// (gl_dynamic.h:191)
    #[link_name = "pglNormal3s"]
    pub static mut pglNormal3s: Option<extern "system" fn(nx: GLshort, ny: GLshort, nz: GLshort)>;
    /// (gl_dynamic.h:192)
    #[link_name = "pglNormal3sv"]
    pub static mut pglNormal3sv: Option<extern "system" fn(v: *const GLshort)>;
    /// (gl_dynamic.h:193)
    #[link_name = "pglNormalPointer"]
    pub static mut pglNormalPointer: Option<extern "system" fn(r#type: GLenum, stride: GLsizei, pointer: *const GLvoid)>;
    /// (gl_dynamic.h:194)
    #[link_name = "pglOrtho"]
    pub static mut pglOrtho: Option<extern "system" fn(left: GLdouble, right: GLdouble, bottom: GLdouble, top: GLdouble, zNear: GLdouble, zFar: GLdouble)>;
    /// (gl_dynamic.h:195)
    #[link_name = "pglPassThrough"]
    pub static mut pglPassThrough: Option<extern "system" fn(token: GLfloat)>;
    /// (gl_dynamic.h:196)
    #[link_name = "pglPixelMapfv"]
    pub static mut pglPixelMapfv: Option<extern "system" fn(map: GLenum, mapsize: GLsizei, values: *const GLfloat)>;
    /// (gl_dynamic.h:197)
    #[link_name = "pglPixelMapuiv"]
    pub static mut pglPixelMapuiv: Option<extern "system" fn(map: GLenum, mapsize: GLsizei, values: *const GLuint)>;
    /// (gl_dynamic.h:198)
    #[link_name = "pglPixelMapusv"]
    pub static mut pglPixelMapusv: Option<extern "system" fn(map: GLenum, mapsize: GLsizei, values: *const GLushort)>;
    /// (gl_dynamic.h:199)
    #[link_name = "pglPixelStoref"]
    pub static mut pglPixelStoref: Option<extern "system" fn(pname: GLenum, param: GLfloat)>;
    /// (gl_dynamic.h:200)
    #[link_name = "pglPixelStorei"]
    pub static mut pglPixelStorei: Option<extern "system" fn(pname: GLenum, param: GLint)>;
    /// (gl_dynamic.h:201)
    #[link_name = "pglPixelTransferf"]
    pub static mut pglPixelTransferf: Option<extern "system" fn(pname: GLenum, param: GLfloat)>;
    /// (gl_dynamic.h:202)
    #[link_name = "pglPixelTransferi"]
    pub static mut pglPixelTransferi: Option<extern "system" fn(pname: GLenum, param: GLint)>;
    /// (gl_dynamic.h:203)
    #[link_name = "pglPixelZoom"]
    pub static mut pglPixelZoom: Option<extern "system" fn(xfactor: GLfloat, yfactor: GLfloat)>;
    /// (gl_dynamic.h:204)
    #[link_name = "pglPointSize"]
    pub static mut pglPointSize: Option<extern "system" fn(size: GLfloat)>;
    /// (gl_dynamic.h:205)
    #[link_name = "pglPolygonMode"]
    pub static mut pglPolygonMode: Option<extern "system" fn(face: GLenum, mode: GLenum)>;
    /// (gl_dynamic.h:206)
    #[link_name = "pglPolygonOffset"]
    pub static mut pglPolygonOffset: Option<extern "system" fn(factor: GLfloat, units: GLfloat)>;
    /// (gl_dynamic.h:207)
    #[link_name = "pglPolygonStipple"]
    pub static mut pglPolygonStipple: Option<extern "system" fn(mask: *const GLubyte)>;
    /// (gl_dynamic.h:208)
    #[link_name = "pglPopAttrib"]
    pub static mut pglPopAttrib: Option<extern "system" fn()>;
    /// (gl_dynamic.h:209)
    #[link_name = "pglPopClientAttrib"]
    pub static mut pglPopClientAttrib: Option<extern "system" fn()>;
    /// (gl_dynamic.h:210)
    #[link_name = "pglPopMatrix"]
    pub static mut pglPopMatrix: Option<extern "system" fn()>;
    /// (gl_dynamic.h:211)
    #[link_name = "pglPopName"]
    pub static mut pglPopName: Option<extern "system" fn()>;
    /// (gl_dynamic.h:212)
    #[link_name = "pglPushAttrib"]
    pub static mut pglPushAttrib: Option<extern "system" fn(mask: GLbitfield)>;
    /// (gl_dynamic.h:213)
    #[link_name = "pglPushClientAttrib"]
    pub static mut pglPushClientAttrib: Option<extern "system" fn(mask: GLbitfield)>;
    /// (gl_dynamic.h:214)
    #[link_name = "pglPushMatrix"]
    pub static mut pglPushMatrix: Option<extern "system" fn()>;
    /// (gl_dynamic.h:215)
    #[link_name = "pglPushName"]
    pub static mut pglPushName: Option<extern "system" fn(name: GLuint)>;
    /// (gl_dynamic.h:216)
    #[link_name = "pglRasterPos2d"]
    pub static mut pglRasterPos2d: Option<extern "system" fn(x: GLdouble, y: GLdouble)>;
    /// (gl_dynamic.h:217)
    #[link_name = "pglRasterPos2dv"]
    pub static mut pglRasterPos2dv: Option<extern "system" fn(v: *const GLdouble)>;
    /// (gl_dynamic.h:218)
    #[link_name = "pglRasterPos2f"]
    pub static mut pglRasterPos2f: Option<extern "system" fn(x: GLfloat, y: GLfloat)>;
    /// (gl_dynamic.h:219)
    #[link_name = "pglRasterPos2fv"]
    pub static mut pglRasterPos2fv: Option<extern "system" fn(v: *const GLfloat)>;
    /// (gl_dynamic.h:220)
    #[link_name = "pglRasterPos2i"]
    pub static mut pglRasterPos2i: Option<extern "system" fn(x: GLint, y: GLint)>;
    /// (gl_dynamic.h:221)
    #[link_name = "pglRasterPos2iv"]
    pub static mut pglRasterPos2iv: Option<extern "system" fn(v: *const GLint)>;
    /// (gl_dynamic.h:222)
    #[link_name = "pglRasterPos2s"]
    pub static mut pglRasterPos2s: Option<extern "system" fn(x: GLshort, y: GLshort)>;
    /// (gl_dynamic.h:223)
    #[link_name = "pglRasterPos2sv"]
    pub static mut pglRasterPos2sv: Option<extern "system" fn(v: *const GLshort)>;
    /// (gl_dynamic.h:224)
    #[link_name = "pglRasterPos3d"]
    pub static mut pglRasterPos3d: Option<extern "system" fn(x: GLdouble, y: GLdouble, z: GLdouble)>;
    /// (gl_dynamic.h:225)
    #[link_name = "pglRasterPos3dv"]
    pub static mut pglRasterPos3dv: Option<extern "system" fn(v: *const GLdouble)>;
    /// (gl_dynamic.h:226)
    #[link_name = "pglRasterPos3f"]
    pub static mut pglRasterPos3f: Option<extern "system" fn(x: GLfloat, y: GLfloat, z: GLfloat)>;
    /// (gl_dynamic.h:227)
    #[link_name = "pglRasterPos3fv"]
    pub static mut pglRasterPos3fv: Option<extern "system" fn(v: *const GLfloat)>;
    /// (gl_dynamic.h:228)
    #[link_name = "pglRasterPos3i"]
    pub static mut pglRasterPos3i: Option<extern "system" fn(x: GLint, y: GLint, z: GLint)>;
    /// (gl_dynamic.h:229)
    #[link_name = "pglRasterPos3iv"]
    pub static mut pglRasterPos3iv: Option<extern "system" fn(v: *const GLint)>;
    /// (gl_dynamic.h:230)
    #[link_name = "pglRasterPos3s"]
    pub static mut pglRasterPos3s: Option<extern "system" fn(x: GLshort, y: GLshort, z: GLshort)>;
    /// (gl_dynamic.h:231)
    #[link_name = "pglRasterPos3sv"]
    pub static mut pglRasterPos3sv: Option<extern "system" fn(v: *const GLshort)>;
    /// (gl_dynamic.h:232)
    #[link_name = "pglRasterPos4d"]
    pub static mut pglRasterPos4d: Option<extern "system" fn(x: GLdouble, y: GLdouble, z: GLdouble, w: GLdouble)>;
    /// (gl_dynamic.h:233)
    #[link_name = "pglRasterPos4dv"]
    pub static mut pglRasterPos4dv: Option<extern "system" fn(v: *const GLdouble)>;
    /// (gl_dynamic.h:234)
    #[link_name = "pglRasterPos4f"]
    pub static mut pglRasterPos4f: Option<extern "system" fn(x: GLfloat, y: GLfloat, z: GLfloat, w: GLfloat)>;
    /// (gl_dynamic.h:235)
    #[link_name = "pglRasterPos4fv"]
    pub static mut pglRasterPos4fv: Option<extern "system" fn(v: *const GLfloat)>;
    /// (gl_dynamic.h:236)
    #[link_name = "pglRasterPos4i"]
    pub static mut pglRasterPos4i: Option<extern "system" fn(x: GLint, y: GLint, z: GLint, w: GLint)>;
    /// (gl_dynamic.h:237)
    #[link_name = "pglRasterPos4iv"]
    pub static mut pglRasterPos4iv: Option<extern "system" fn(v: *const GLint)>;
    /// (gl_dynamic.h:238)
    #[link_name = "pglRasterPos4s"]
    pub static mut pglRasterPos4s: Option<extern "system" fn(x: GLshort, y: GLshort, z: GLshort, w: GLshort)>;
    /// (gl_dynamic.h:239)
    #[link_name = "pglRasterPos4sv"]
    pub static mut pglRasterPos4sv: Option<extern "system" fn(v: *const GLshort)>;
    /// (gl_dynamic.h:240)
    #[link_name = "pglReadBuffer"]
    pub static mut pglReadBuffer: Option<extern "system" fn(mode: GLenum)>;
    /// (gl_dynamic.h:241)
    #[link_name = "pglReadPixels"]
    pub static mut pglReadPixels: Option<extern "system" fn(x: GLint, y: GLint, width: GLsizei, height: GLsizei, format: GLenum, r#type: GLenum, pixels: *mut GLvoid)>;
    /// (gl_dynamic.h:242)
    #[link_name = "pglRectd"]
    pub static mut pglRectd: Option<extern "system" fn(x1: GLdouble, y1: GLdouble, x2: GLdouble, y2: GLdouble)>;
    /// (gl_dynamic.h:243)
    #[link_name = "pglRectdv"]
    pub static mut pglRectdv: Option<extern "system" fn(v1: *const GLdouble, v2: *const GLdouble)>;
    /// (gl_dynamic.h:244)
    #[link_name = "pglRectf"]
    pub static mut pglRectf: Option<extern "system" fn(x1: GLfloat, y1: GLfloat, x2: GLfloat, y2: GLfloat)>;
    /// (gl_dynamic.h:245)
    #[link_name = "pglRectfv"]
    pub static mut pglRectfv: Option<extern "system" fn(v1: *const GLfloat, v2: *const GLfloat)>;
    /// (gl_dynamic.h:246)
    #[link_name = "pglRecti"]
    pub static mut pglRecti: Option<extern "system" fn(x1: GLint, y1: GLint, x2: GLint, y2: GLint)>;
    /// (gl_dynamic.h:247)
    #[link_name = "pglRectiv"]
    pub static mut pglRectiv: Option<extern "system" fn(v1: *const GLint, v2: *const GLint)>;
    /// (gl_dynamic.h:248)
    #[link_name = "pglRects"]
    pub static mut pglRects: Option<extern "system" fn(x1: GLshort, y1: GLshort, x2: GLshort, y2: GLshort)>;
    /// (gl_dynamic.h:249)
    #[link_name = "pglRectsv"]
    pub static mut pglRectsv: Option<extern "system" fn(v1: *const GLshort, v2: *const GLshort)>;
    /// (gl_dynamic.h:250)
    #[link_name = "pglRotated"]
    pub static mut pglRotated: Option<extern "system" fn(angle: GLdouble, x: GLdouble, y: GLdouble, z: GLdouble)>;
    /// (gl_dynamic.h:251)
    #[link_name = "pglRotatef"]
    pub static mut pglRotatef: Option<extern "system" fn(angle: GLfloat, x: GLfloat, y: GLfloat, z: GLfloat)>;
    /// (gl_dynamic.h:252)
    #[link_name = "pglScaled"]
    pub static mut pglScaled: Option<extern "system" fn(x: GLdouble, y: GLdouble, z: GLdouble)>;
    /// (gl_dynamic.h:253)
    #[link_name = "pglScalef"]
    pub static mut pglScalef: Option<extern "system" fn(x: GLfloat, y: GLfloat, z: GLfloat)>;
    /// (gl_dynamic.h:254)
    #[link_name = "pglScissor"]
    pub static mut pglScissor: Option<extern "system" fn(x: GLint, y: GLint, width: GLsizei, height: GLsizei)>;
    /// (gl_dynamic.h:255)
    #[link_name = "pglSelectBuffer"]
    pub static mut pglSelectBuffer: Option<extern "system" fn(size: GLsizei, buffer: *mut GLuint)>;
    /// (gl_dynamic.h:256)
    #[link_name = "pglShadeModel"]
    pub static mut pglShadeModel: Option<extern "system" fn(mode: GLenum)>;
    /// (gl_dynamic.h:257)
    #[link_name = "pglStencilFunc"]
    pub static mut pglStencilFunc: Option<extern "system" fn(func: GLenum, r#ref: GLint, mask: GLuint)>;
    /// (gl_dynamic.h:258)
    #[link_name = "pglStencilMask"]
    pub static mut pglStencilMask: Option<extern "system" fn(mask: GLuint)>;
    /// (gl_dynamic.h:259)
    #[link_name = "pglStencilOp"]
    pub static mut pglStencilOp: Option<extern "system" fn(fail: GLenum, zfail: GLenum, zpass: GLenum)>;
    /// (gl_dynamic.h:260)
    #[link_name = "pglTexCoord1d"]
    pub static mut pglTexCoord1d: Option<extern "system" fn(s: GLdouble)>;
    /// (gl_dynamic.h:261)
    #[link_name = "pglTexCoord1dv"]
    pub static mut pglTexCoord1dv: Option<extern "system" fn(v: *const GLdouble)>;
    /// (gl_dynamic.h:262)
    #[link_name = "pglTexCoord1f"]
    pub static mut pglTexCoord1f: Option<extern "system" fn(s: GLfloat)>;
    /// (gl_dynamic.h:263)
    #[link_name = "pglTexCoord1fv"]
    pub static mut pglTexCoord1fv: Option<extern "system" fn(v: *const GLfloat)>;
    /// (gl_dynamic.h:264)
    #[link_name = "pglTexCoord1i"]
    pub static mut pglTexCoord1i: Option<extern "system" fn(s: GLint)>;
    /// (gl_dynamic.h:265)
    #[link_name = "pglTexCoord1iv"]
    pub static mut pglTexCoord1iv: Option<extern "system" fn(v: *const GLint)>;
    /// (gl_dynamic.h:266)
    #[link_name = "pglTexCoord1s"]
    pub static mut pglTexCoord1s: Option<extern "system" fn(s: GLshort)>;
    /// (gl_dynamic.h:267)
    #[link_name = "pglTexCoord1sv"]
    pub static mut pglTexCoord1sv: Option<extern "system" fn(v: *const GLshort)>;
    /// (gl_dynamic.h:268)
    #[link_name = "pglTexCoord2d"]
    pub static mut pglTexCoord2d: Option<extern "system" fn(s: GLdouble, t: GLdouble)>;
    /// (gl_dynamic.h:269)
    #[link_name = "pglTexCoord2dv"]
    pub static mut pglTexCoord2dv: Option<extern "system" fn(v: *const GLdouble)>;
    /// (gl_dynamic.h:270)
    #[link_name = "pglTexCoord2f"]
    pub static mut pglTexCoord2f: Option<extern "system" fn(s: GLfloat, t: GLfloat)>;
    /// (gl_dynamic.h:271)
    #[link_name = "pglTexCoord2fv"]
    pub static mut pglTexCoord2fv: Option<extern "system" fn(v: *const GLfloat)>;
    /// (gl_dynamic.h:272)
    #[link_name = "pglTexCoord2i"]
    pub static mut pglTexCoord2i: Option<extern "system" fn(s: GLint, t: GLint)>;
    /// (gl_dynamic.h:273)
    #[link_name = "pglTexCoord2iv"]
    pub static mut pglTexCoord2iv: Option<extern "system" fn(v: *const GLint)>;
    /// (gl_dynamic.h:274)
    #[link_name = "pglTexCoord2s"]
    pub static mut pglTexCoord2s: Option<extern "system" fn(s: GLshort, t: GLshort)>;
    /// (gl_dynamic.h:275)
    #[link_name = "pglTexCoord2sv"]
    pub static mut pglTexCoord2sv: Option<extern "system" fn(v: *const GLshort)>;
    /// (gl_dynamic.h:276)
    #[link_name = "pglTexCoord3d"]
    pub static mut pglTexCoord3d: Option<extern "system" fn(s: GLdouble, t: GLdouble, r: GLdouble)>;
    /// (gl_dynamic.h:277)
    #[link_name = "pglTexCoord3dv"]
    pub static mut pglTexCoord3dv: Option<extern "system" fn(v: *const GLdouble)>;
    /// (gl_dynamic.h:278)
    #[link_name = "pglTexCoord3f"]
    pub static mut pglTexCoord3f: Option<extern "system" fn(s: GLfloat, t: GLfloat, r: GLfloat)>;
    /// (gl_dynamic.h:279)
    #[link_name = "pglTexCoord3fv"]
    pub static mut pglTexCoord3fv: Option<extern "system" fn(v: *const GLfloat)>;
    /// (gl_dynamic.h:280)
    #[link_name = "pglTexCoord3i"]
    pub static mut pglTexCoord3i: Option<extern "system" fn(s: GLint, t: GLint, r: GLint)>;
    /// (gl_dynamic.h:281)
    #[link_name = "pglTexCoord3iv"]
    pub static mut pglTexCoord3iv: Option<extern "system" fn(v: *const GLint)>;
    /// (gl_dynamic.h:282)
    #[link_name = "pglTexCoord3s"]
    pub static mut pglTexCoord3s: Option<extern "system" fn(s: GLshort, t: GLshort, r: GLshort)>;
    /// (gl_dynamic.h:283)
    #[link_name = "pglTexCoord3sv"]
    pub static mut pglTexCoord3sv: Option<extern "system" fn(v: *const GLshort)>;
    /// (gl_dynamic.h:284)
    #[link_name = "pglTexCoord4d"]
    pub static mut pglTexCoord4d: Option<extern "system" fn(s: GLdouble, t: GLdouble, r: GLdouble, q: GLdouble)>;
    /// (gl_dynamic.h:285)
    #[link_name = "pglTexCoord4dv"]
    pub static mut pglTexCoord4dv: Option<extern "system" fn(v: *const GLdouble)>;
    /// (gl_dynamic.h:286)
    #[link_name = "pglTexCoord4f"]
    pub static mut pglTexCoord4f: Option<extern "system" fn(s: GLfloat, t: GLfloat, r: GLfloat, q: GLfloat)>;
    /// (gl_dynamic.h:287)
    #[link_name = "pglTexCoord4fv"]
    pub static mut pglTexCoord4fv: Option<extern "system" fn(v: *const GLfloat)>;
    /// (gl_dynamic.h:288)
    #[link_name = "pglTexCoord4i"]
    pub static mut pglTexCoord4i: Option<extern "system" fn(s: GLint, t: GLint, r: GLint, q: GLint)>;
    /// (gl_dynamic.h:289)
    #[link_name = "pglTexCoord4iv"]
    pub static mut pglTexCoord4iv: Option<extern "system" fn(v: *const GLint)>;
    /// (gl_dynamic.h:290)
    #[link_name = "pglTexCoord4s"]
    pub static mut pglTexCoord4s: Option<extern "system" fn(s: GLshort, t: GLshort, r: GLshort, q: GLshort)>;
    /// (gl_dynamic.h:291)
    #[link_name = "pglTexCoord4sv"]
    pub static mut pglTexCoord4sv: Option<extern "system" fn(v: *const GLshort)>;
    /// (gl_dynamic.h:292)
    #[link_name = "pglTexCoordPointer"]
    pub static mut pglTexCoordPointer: Option<extern "system" fn(size: GLint, r#type: GLenum, stride: GLsizei, pointer: *const GLvoid)>;
    /// (gl_dynamic.h:293)
    #[link_name = "pglTexEnvf"]
    pub static mut pglTexEnvf: Option<extern "system" fn(target: GLenum, pname: GLenum, param: GLfloat)>;
    /// (gl_dynamic.h:294)
    #[link_name = "pglTexEnvfv"]
    pub static mut pglTexEnvfv: Option<extern "system" fn(target: GLenum, pname: GLenum, params: *const GLfloat)>;
    /// (gl_dynamic.h:295)
    #[link_name = "pglTexEnvi"]
    pub static mut pglTexEnvi: Option<extern "system" fn(target: GLenum, pname: GLenum, param: GLint)>;
    /// (gl_dynamic.h:296)
    #[link_name = "pglTexEnviv"]
    pub static mut pglTexEnviv: Option<extern "system" fn(target: GLenum, pname: GLenum, params: *const GLint)>;
    /// (gl_dynamic.h:297)
    #[link_name = "pglTexGend"]
    pub static mut pglTexGend: Option<extern "system" fn(coord: GLenum, pname: GLenum, param: GLdouble)>;
    /// (gl_dynamic.h:298)
    #[link_name = "pglTexGendv"]
    pub static mut pglTexGendv: Option<extern "system" fn(coord: GLenum, pname: GLenum, params: *const GLdouble)>;
    /// (gl_dynamic.h:299)
    #[link_name = "pglTexGenf"]
    pub static mut pglTexGenf: Option<extern "system" fn(coord: GLenum, pname: GLenum, param: GLfloat)>;
    /// (gl_dynamic.h:300)
    #[link_name = "pglTexGenfv"]
    pub static mut pglTexGenfv: Option<extern "system" fn(coord: GLenum, pname: GLenum, params: *const GLfloat)>;
    /// (gl_dynamic.h:301)
    #[link_name = "pglTexGeni"]
    pub static mut pglTexGeni: Option<extern "system" fn(coord: GLenum, pname: GLenum, param: GLint)>;
    /// (gl_dynamic.h:302)
    #[link_name = "pglTexGeniv"]
    pub static mut pglTexGeniv: Option<extern "system" fn(coord: GLenum, pname: GLenum, params: *const GLint)>;
    /// (gl_dynamic.h:303)
    #[link_name = "pglTexImage1D"]
    pub static mut pglTexImage1D: Option<extern "system" fn(target: GLenum, level: GLint, internalformat: GLint, width: GLsizei, border: GLint, format: GLenum, r#type: GLenum, pixels: *const GLvoid)>;
    /// (gl_dynamic.h:304)
    #[link_name = "pglTexImage2D"]
    pub static mut pglTexImage2D: Option<extern "system" fn(target: GLenum, level: GLint, internalformat: GLint, width: GLsizei, height: GLsizei, border: GLint, format: GLenum, r#type: GLenum, pixels: *const GLvoid)>;
    /// (gl_dynamic.h:305)
    #[link_name = "pglTexParameterf"]
    pub static mut pglTexParameterf: Option<extern "system" fn(target: GLenum, pname: GLenum, param: GLfloat)>;
    /// (gl_dynamic.h:306)
    #[link_name = "pglTexParameterfv"]
    pub static mut pglTexParameterfv: Option<extern "system" fn(target: GLenum, pname: GLenum, params: *const GLfloat)>;
    /// (gl_dynamic.h:307)
    #[link_name = "pglTexParameteri"]
    pub static mut pglTexParameteri: Option<extern "system" fn(target: GLenum, pname: GLenum, param: GLint)>;
    /// (gl_dynamic.h:308)
    #[link_name = "pglTexParameteriv"]
    pub static mut pglTexParameteriv: Option<extern "system" fn(target: GLenum, pname: GLenum, params: *const GLint)>;
    /// (gl_dynamic.h:309)
    #[link_name = "pglTexSubImage1D"]
    pub static mut pglTexSubImage1D: Option<extern "system" fn(target: GLenum, level: GLint, xoffset: GLint, width: GLsizei, format: GLenum, r#type: GLenum, pixels: *const GLvoid)>;
    /// (gl_dynamic.h:310)
    #[link_name = "pglTexSubImage2D"]
    pub static mut pglTexSubImage2D: Option<extern "system" fn(target: GLenum, level: GLint, xoffset: GLint, yoffset: GLint, width: GLsizei, height: GLsizei, format: GLenum, r#type: GLenum, pixels: *const GLvoid)>;
    /// (gl_dynamic.h:311)
    #[link_name = "pglTranslated"]
    pub static mut pglTranslated: Option<extern "system" fn(x: GLdouble, y: GLdouble, z: GLdouble)>;
    /// (gl_dynamic.h:312)
    #[link_name = "pglTranslatef"]
    pub static mut pglTranslatef: Option<extern "system" fn(x: GLfloat, y: GLfloat, z: GLfloat)>;
    /// (gl_dynamic.h:313)
    #[link_name = "pglVertex2d"]
    pub static mut pglVertex2d: Option<extern "system" fn(x: GLdouble, y: GLdouble)>;
    /// (gl_dynamic.h:314)
    #[link_name = "pglVertex2dv"]
    pub static mut pglVertex2dv: Option<extern "system" fn(v: *const GLdouble)>;
    /// (gl_dynamic.h:315)
    #[link_name = "pglVertex2f"]
    pub static mut pglVertex2f: Option<extern "system" fn(x: GLfloat, y: GLfloat)>;
    /// (gl_dynamic.h:316)
    #[link_name = "pglVertex2fv"]
    pub static mut pglVertex2fv: Option<extern "system" fn(v: *const GLfloat)>;
    /// (gl_dynamic.h:317)
    #[link_name = "pglVertex2i"]
    pub static mut pglVertex2i: Option<extern "system" fn(x: GLint, y: GLint)>;
    /// (gl_dynamic.h:318)
    #[link_name = "pglVertex2iv"]
    pub static mut pglVertex2iv: Option<extern "system" fn(v: *const GLint)>;
    /// (gl_dynamic.h:319)
    #[link_name = "pglVertex2s"]
    pub static mut pglVertex2s: Option<extern "system" fn(x: GLshort, y: GLshort)>;
    /// (gl_dynamic.h:320)
    #[link_name = "pglVertex2sv"]
    pub static mut pglVertex2sv: Option<extern "system" fn(v: *const GLshort)>;
    /// (gl_dynamic.h:321)
    #[link_name = "pglVertex3d"]
    pub static mut pglVertex3d: Option<extern "system" fn(x: GLdouble, y: GLdouble, z: GLdouble)>;
    /// (gl_dynamic.h:322)
    #[link_name = "pglVertex3dv"]
    pub static mut pglVertex3dv: Option<extern "system" fn(v: *const GLdouble)>;
    /// (gl_dynamic.h:323)
    #[link_name = "pglVertex3f"]
    pub static mut pglVertex3f: Option<extern "system" fn(x: GLfloat, y: GLfloat, z: GLfloat)>;
    /// (gl_dynamic.h:324)
    #[link_name = "pglVertex3fv"]
    pub static mut pglVertex3fv: Option<extern "system" fn(v: *const GLfloat)>;
    /// (gl_dynamic.h:325)
    #[link_name = "pglVertex3i"]
    pub static mut pglVertex3i: Option<extern "system" fn(x: GLint, y: GLint, z: GLint)>;
    /// (gl_dynamic.h:326)
    #[link_name = "pglVertex3iv"]
    pub static mut pglVertex3iv: Option<extern "system" fn(v: *const GLint)>;
    /// (gl_dynamic.h:327)
    #[link_name = "pglVertex3s"]
    pub static mut pglVertex3s: Option<extern "system" fn(x: GLshort, y: GLshort, z: GLshort)>;
    /// (gl_dynamic.h:328)
    #[link_name = "pglVertex3sv"]
    pub static mut pglVertex3sv: Option<extern "system" fn(v: *const GLshort)>;
    /// (gl_dynamic.h:329)
    #[link_name = "pglVertex4d"]
    pub static mut pglVertex4d: Option<extern "system" fn(x: GLdouble, y: GLdouble, z: GLdouble, w: GLdouble)>;
    /// (gl_dynamic.h:330)
    #[link_name = "pglVertex4dv"]
    pub static mut pglVertex4dv: Option<extern "system" fn(v: *const GLdouble)>;
    /// (gl_dynamic.h:331)
    #[link_name = "pglVertex4f"]
    pub static mut pglVertex4f: Option<extern "system" fn(x: GLfloat, y: GLfloat, z: GLfloat, w: GLfloat)>;
    /// (gl_dynamic.h:332)
    #[link_name = "pglVertex4fv"]
    pub static mut pglVertex4fv: Option<extern "system" fn(v: *const GLfloat)>;
    /// (gl_dynamic.h:333)
    #[link_name = "pglVertex4i"]
    pub static mut pglVertex4i: Option<extern "system" fn(x: GLint, y: GLint, z: GLint, w: GLint)>;
    /// (gl_dynamic.h:334)
    #[link_name = "pglVertex4iv"]
    pub static mut pglVertex4iv: Option<extern "system" fn(v: *const GLint)>;
    /// (gl_dynamic.h:335)
    #[link_name = "pglVertex4s"]
    pub static mut pglVertex4s: Option<extern "system" fn(x: GLshort, y: GLshort, z: GLshort, w: GLshort)>;
    /// (gl_dynamic.h:336)
    #[link_name = "pglVertex4sv"]
    pub static mut pglVertex4sv: Option<extern "system" fn(v: *const GLshort)>;
    /// (gl_dynamic.h:337)
    #[link_name = "pglVertexPointer"]
    pub static mut pglVertexPointer: Option<extern "system" fn(size: GLint, r#type: GLenum, stride: GLsizei, pointer: *const GLvoid)>;
    /// (gl_dynamic.h:338)
    #[link_name = "pglViewport"]
    pub static mut pglViewport: Option<extern "system" fn(x: GLint, y: GLint, width: GLsizei, height: GLsizei)>;
    /// (gl_dynamic.h:339)
    #[link_name = "pglPointParameterfEXT"]
    pub static mut pglPointParameterfEXT: Option<extern "system" fn(param: GLenum, value: GLfloat)>;
    /// (gl_dynamic.h:340)
    #[link_name = "pglPointParameterfvEXT"]
    pub static mut pglPointParameterfvEXT: Option<extern "system" fn(param: GLenum, value: *const GLfloat)>;
    /// (gl_dynamic.h:341)
    #[link_name = "pglLockArraysEXT"]
    pub static mut pglLockArraysEXT: Option<extern "system" fn(a0: core::ffi::c_int, a1: core::ffi::c_int)>;
    /// (gl_dynamic.h:342)
    #[link_name = "pglUnlockArraysEXT"]
    pub static mut pglUnlockArraysEXT: Option<extern "system" fn()>;
    /// (gl_dynamic.h:343)
    #[link_name = "pglActiveTextureARB"]
    pub static mut pglActiveTextureARB: Option<extern "system" fn(a0: GLenum)>;
    /// (gl_dynamic.h:344)
    #[link_name = "pglClientActiveTextureARB"]
    pub static mut pglClientActiveTextureARB: Option<extern "system" fn(a0: GLenum)>;
    /// (gl_dynamic.h:345)
    #[link_name = "pglGetCompressedTexImage"]
    pub static mut pglGetCompressedTexImage: Option<extern "system" fn(target: GLenum, lod: GLint, data: *const GLvoid)>;
    /// (gl_dynamic.h:346)
    #[link_name = "pglDrawRangeElements"]
    pub static mut pglDrawRangeElements: Option<extern "system" fn(mode: GLenum, start: GLuint, end: GLuint, count: GLsizei, r#type: GLenum, indices: *const GLvoid)>;
    /// (gl_dynamic.h:347)
    #[link_name = "pglDrawRangeElementsEXT"]
    pub static mut pglDrawRangeElementsEXT: Option<extern "system" fn(mode: GLenum, start: GLuint, end: GLuint, count: GLsizei, r#type: GLenum, indices: *const GLvoid)>;
    /// (gl_dynamic.h:348)
    #[link_name = "pglMultiTexCoord1f"]
    pub static mut pglMultiTexCoord1f: Option<extern "system" fn(a0: GLenum, a1: GLfloat)>;
    /// (gl_dynamic.h:349)
    #[link_name = "pglMultiTexCoord2f"]
    pub static mut pglMultiTexCoord2f: Option<extern "system" fn(a0: GLenum, a1: GLfloat, a2: GLfloat)>;
    /// (gl_dynamic.h:350)
    #[link_name = "pglMultiTexCoord3f"]
    pub static mut pglMultiTexCoord3f: Option<extern "system" fn(a0: GLenum, a1: GLfloat, a2: GLfloat, a3: GLfloat)>;
    /// (gl_dynamic.h:351)
    #[link_name = "pglMultiTexCoord4f"]
    pub static mut pglMultiTexCoord4f: Option<extern "system" fn(a0: GLenum, a1: GLfloat, a2: GLfloat, a3: GLfloat, a4: GLfloat)>;
    /// (gl_dynamic.h:352)
    #[link_name = "pglActiveTexture"]
    pub static mut pglActiveTexture: Option<extern "system" fn(a0: GLenum)>;
    /// (gl_dynamic.h:353)
    #[link_name = "pglClientActiveTexture"]
    pub static mut pglClientActiveTexture: Option<extern "system" fn(a0: GLenum)>;
    /// (gl_dynamic.h:354)
    #[link_name = "pglCompressedTexImage3DARB"]
    pub static mut pglCompressedTexImage3DARB: Option<extern "system" fn(target: GLenum, level: GLint, internalformat: GLenum, width: GLsizei, height: GLsizei, depth: GLsizei, border: GLint, imageSize: GLsizei, data: *const core::ffi::c_void)>;
    /// (gl_dynamic.h:355)
    #[link_name = "pglCompressedTexImage2DARB"]
    pub static mut pglCompressedTexImage2DARB: Option<extern "system" fn(target: GLenum, level: GLint, internalformat: GLenum, width: GLsizei, height: GLsizei, border: GLint, imageSize: GLsizei, data: *const core::ffi::c_void)>;
    /// (gl_dynamic.h:356)
    #[link_name = "pglCompressedTexImage1DARB"]
    pub static mut pglCompressedTexImage1DARB: Option<extern "system" fn(target: GLenum, level: GLint, internalformat: GLenum, width: GLsizei, border: GLint, imageSize: GLsizei, data: *const core::ffi::c_void)>;
    /// (gl_dynamic.h:357)
    #[link_name = "pglCompressedTexSubImage3DARB"]
    pub static mut pglCompressedTexSubImage3DARB: Option<extern "system" fn(target: GLenum, level: GLint, xoffset: GLint, yoffset: GLint, zoffset: GLint, width: GLsizei, height: GLsizei, depth: GLsizei, format: GLenum, imageSize: GLsizei, data: *const core::ffi::c_void)>;
    /// (gl_dynamic.h:358)
    #[link_name = "pglCompressedTexSubImage2DARB"]
    pub static mut pglCompressedTexSubImage2DARB: Option<extern "system" fn(target: GLenum, level: GLint, xoffset: GLint, yoffset: GLint, width: GLsizei, height: GLsizei, format: GLenum, imageSize: GLsizei, data: *const core::ffi::c_void)>;
    /// (gl_dynamic.h:359)
    #[link_name = "pglCompressedTexSubImage1DARB"]
    pub static mut pglCompressedTexSubImage1DARB: Option<extern "system" fn(target: GLenum, level: GLint, xoffset: GLint, width: GLsizei, format: GLenum, imageSize: GLsizei, data: *const core::ffi::c_void)>;
    /// (gl_dynamic.h:360)
    #[link_name = "pglDeleteObjectARB"]
    pub static mut pglDeleteObjectARB: Option<extern "system" fn(obj: GLhandleARB)>;
    /// (gl_dynamic.h:361)
    #[link_name = "pglGetHandleARB"]
    pub static mut pglGetHandleARB: Option<extern "system" fn(pname: GLenum) -> GLhandleARB>;
    /// (gl_dynamic.h:362)
    #[link_name = "pglDetachObjectARB"]
    pub static mut pglDetachObjectARB: Option<extern "system" fn(containerObj: GLhandleARB, attachedObj: GLhandleARB)>;
    /// (gl_dynamic.h:363)
    #[link_name = "pglCreateShaderObjectARB"]
    pub static mut pglCreateShaderObjectARB: Option<extern "system" fn(shaderType: GLenum) -> GLhandleARB>;
    /// (gl_dynamic.h:364)
    #[link_name = "pglShaderSourceARB"]
    pub static mut pglShaderSourceARB: Option<extern "system" fn(shaderObj: GLhandleARB, count: GLsizei, string: *const *const GLcharARB, length: *const GLint)>;
    /// (gl_dynamic.h:365)
    #[link_name = "pglCompileShaderARB"]
    pub static mut pglCompileShaderARB: Option<extern "system" fn(shaderObj: GLhandleARB)>;
    /// (gl_dynamic.h:366)
    #[link_name = "pglCreateProgramObjectARB"]
    pub static mut pglCreateProgramObjectARB: Option<extern "system" fn() -> GLhandleARB>;
    /// (gl_dynamic.h:367)
    #[link_name = "pglAttachObjectARB"]
    pub static mut pglAttachObjectARB: Option<extern "system" fn(containerObj: GLhandleARB, obj: GLhandleARB)>;
    /// (gl_dynamic.h:368)
    #[link_name = "pglLinkProgramARB"]
    pub static mut pglLinkProgramARB: Option<extern "system" fn(programObj: GLhandleARB)>;
    /// (gl_dynamic.h:369)
    #[link_name = "pglUseProgramObjectARB"]
    pub static mut pglUseProgramObjectARB: Option<extern "system" fn(programObj: GLhandleARB)>;
    /// (gl_dynamic.h:370)
    #[link_name = "pglValidateProgramARB"]
    pub static mut pglValidateProgramARB: Option<extern "system" fn(programObj: GLhandleARB)>;
    /// (gl_dynamic.h:371)
    #[link_name = "pglBindProgramARB"]
    pub static mut pglBindProgramARB: Option<extern "system" fn(target: GLenum, program: GLuint)>;
    /// (gl_dynamic.h:372)
    #[link_name = "pglDeleteProgramsARB"]
    pub static mut pglDeleteProgramsARB: Option<extern "system" fn(n: GLsizei, programs: *const GLuint)>;
    /// (gl_dynamic.h:373)
    #[link_name = "pglGenProgramsARB"]
    pub static mut pglGenProgramsARB: Option<extern "system" fn(n: GLsizei, programs: *mut GLuint)>;
    /// (gl_dynamic.h:374)
    #[link_name = "pglProgramStringARB"]
    pub static mut pglProgramStringARB: Option<extern "system" fn(target: GLenum, format: GLenum, len: GLsizei, string: *const GLvoid)>;
    /// (gl_dynamic.h:375)
    #[link_name = "pglProgramEnvParameter4fARB"]
    pub static mut pglProgramEnvParameter4fARB: Option<extern "system" fn(target: GLenum, index: GLuint, x: GLfloat, y: GLfloat, z: GLfloat, w: GLfloat)>;
    /// (gl_dynamic.h:376)
    #[link_name = "pglProgramLocalParameter4fARB"]
    pub static mut pglProgramLocalParameter4fARB: Option<extern "system" fn(target: GLenum, index: GLuint, x: GLfloat, y: GLfloat, z: GLfloat, w: GLfloat)>;
    /// (gl_dynamic.h:377)
    #[link_name = "pglUniform1fARB"]
    pub static mut pglUniform1fARB: Option<extern "system" fn(location: GLint, v0: GLfloat)>;
    /// (gl_dynamic.h:378)
    #[link_name = "pglUniform2fARB"]
    pub static mut pglUniform2fARB: Option<extern "system" fn(location: GLint, v0: GLfloat, v1: GLfloat)>;
    /// (gl_dynamic.h:379)
    #[link_name = "pglUniform3fARB"]
    pub static mut pglUniform3fARB: Option<extern "system" fn(location: GLint, v0: GLfloat, v1: GLfloat, v2: GLfloat)>;
    /// (gl_dynamic.h:380)
    #[link_name = "pglUniform4fARB"]
    pub static mut pglUniform4fARB: Option<extern "system" fn(location: GLint, v0: GLfloat, v1: GLfloat, v2: GLfloat, v3: GLfloat)>;
    /// (gl_dynamic.h:381)
    #[link_name = "pglUniform1iARB"]
    pub static mut pglUniform1iARB: Option<extern "system" fn(location: GLint, v0: GLint)>;
    /// (gl_dynamic.h:382)
    #[link_name = "pglUniform2iARB"]
    pub static mut pglUniform2iARB: Option<extern "system" fn(location: GLint, v0: GLint, v1: GLint)>;
    /// (gl_dynamic.h:383)
    #[link_name = "pglUniform3iARB"]
    pub static mut pglUniform3iARB: Option<extern "system" fn(location: GLint, v0: GLint, v1: GLint, v2: GLint)>;
    /// (gl_dynamic.h:384)
    #[link_name = "pglUniform4iARB"]
    pub static mut pglUniform4iARB: Option<extern "system" fn(location: GLint, v0: GLint, v1: GLint, v2: GLint, v3: GLint)>;
    /// (gl_dynamic.h:385)
    #[link_name = "pglUniform1fvARB"]
    pub static mut pglUniform1fvARB: Option<extern "system" fn(location: GLint, count: GLsizei, value: *const GLfloat)>;
    /// (gl_dynamic.h:386)
    #[link_name = "pglUniform2fvARB"]
    pub static mut pglUniform2fvARB: Option<extern "system" fn(location: GLint, count: GLsizei, value: *const GLfloat)>;
    /// (gl_dynamic.h:387)
    #[link_name = "pglUniform3fvARB"]
    pub static mut pglUniform3fvARB: Option<extern "system" fn(location: GLint, count: GLsizei, value: *const GLfloat)>;
    /// (gl_dynamic.h:388)
    #[link_name = "pglUniform4fvARB"]
    pub static mut pglUniform4fvARB: Option<extern "system" fn(location: GLint, count: GLsizei, value: *const GLfloat)>;
    /// (gl_dynamic.h:389)
    #[link_name = "pglUniform1ivARB"]
    pub static mut pglUniform1ivARB: Option<extern "system" fn(location: GLint, count: GLsizei, value: *const GLint)>;
    /// (gl_dynamic.h:390)
    #[link_name = "pglUniform2ivARB"]
    pub static mut pglUniform2ivARB: Option<extern "system" fn(location: GLint, count: GLsizei, value: *const GLint)>;
    /// (gl_dynamic.h:391)
    #[link_name = "pglUniform3ivARB"]
    pub static mut pglUniform3ivARB: Option<extern "system" fn(location: GLint, count: GLsizei, value: *const GLint)>;
    /// (gl_dynamic.h:392)
    #[link_name = "pglUniform4ivARB"]
    pub static mut pglUniform4ivARB: Option<extern "system" fn(location: GLint, count: GLsizei, value: *const GLint)>;
    /// (gl_dynamic.h:393)
    #[link_name = "pglUniformMatrix2fvARB"]
    pub static mut pglUniformMatrix2fvARB: Option<extern "system" fn(location: GLint, count: GLsizei, transpose: GLboolean, value: *const GLfloat)>;
    /// (gl_dynamic.h:394)
    #[link_name = "pglUniformMatrix3fvARB"]
    pub static mut pglUniformMatrix3fvARB: Option<extern "system" fn(location: GLint, count: GLsizei, transpose: GLboolean, value: *const GLfloat)>;
    /// (gl_dynamic.h:395)
    #[link_name = "pglUniformMatrix4fvARB"]
    pub static mut pglUniformMatrix4fvARB: Option<extern "system" fn(location: GLint, count: GLsizei, transpose: GLboolean, value: *const GLfloat)>;
    /// (gl_dynamic.h:396)
    #[link_name = "pglGetObjectParameterfvARB"]
    pub static mut pglGetObjectParameterfvARB: Option<extern "system" fn(obj: GLhandleARB, pname: GLenum, params: *mut GLfloat)>;
    /// (gl_dynamic.h:397)
    #[link_name = "pglGetObjectParameterivARB"]
    pub static mut pglGetObjectParameterivARB: Option<extern "system" fn(obj: GLhandleARB, pname: GLenum, params: *mut GLint)>;
    /// (gl_dynamic.h:398)
    #[link_name = "pglGetInfoLogARB"]
    pub static mut pglGetInfoLogARB: Option<extern "system" fn(obj: GLhandleARB, maxLength: GLsizei, length: *mut GLsizei, infoLog: *mut GLcharARB)>;
    /// (gl_dynamic.h:399)
    #[link_name = "pglGetAttachedObjectsARB"]
    pub static mut pglGetAttachedObjectsARB: Option<extern "system" fn(containerObj: GLhandleARB, maxCount: GLsizei, count: *mut GLsizei, obj: *mut GLhandleARB)>;
    /// (gl_dynamic.h:400)
    #[link_name = "pglGetUniformLocationARB"]
    pub static mut pglGetUniformLocationARB: Option<extern "system" fn(programObj: GLhandleARB, name: *const GLcharARB) -> GLint>;
    /// (gl_dynamic.h:401)
    #[link_name = "pglGetActiveUniformARB"]
    pub static mut pglGetActiveUniformARB: Option<extern "system" fn(programObj: GLhandleARB, index: GLuint, maxLength: GLsizei, length: *mut GLsizei, size: *mut GLint, r#type: *mut GLenum, name: *mut GLcharARB)>;
    /// (gl_dynamic.h:402)
    #[link_name = "pglGetUniformfvARB"]
    pub static mut pglGetUniformfvARB: Option<extern "system" fn(programObj: GLhandleARB, location: GLint, params: *mut GLfloat)>;
    /// (gl_dynamic.h:403)
    #[link_name = "pglGetUniformivARB"]
    pub static mut pglGetUniformivARB: Option<extern "system" fn(programObj: GLhandleARB, location: GLint, params: *mut GLint)>;
    /// (gl_dynamic.h:404)
    #[link_name = "pglGetShaderSourceARB"]
    pub static mut pglGetShaderSourceARB: Option<extern "system" fn(obj: GLhandleARB, maxLength: GLsizei, length: *mut GLsizei, source: *mut GLcharARB)>;
    /// (gl_dynamic.h:405)
    #[link_name = "pglTexImage3D"]
    pub static mut pglTexImage3D: Option<extern "system" fn(target: GLenum, level: GLint, internalFormat: GLenum, width: GLsizei, height: GLsizei, depth: GLsizei, border: GLint, format: GLenum, r#type: GLenum, pixels: *const GLvoid)>;
    /// (gl_dynamic.h:406)
    #[link_name = "pglTexSubImage3D"]
    pub static mut pglTexSubImage3D: Option<extern "system" fn(target: GLenum, level: GLint, xoffset: GLint, yoffset: GLint, zoffset: GLint, width: GLsizei, height: GLsizei, depth: GLsizei, format: GLenum, r#type: GLenum, pixels: *const GLvoid)>;
    /// (gl_dynamic.h:407)
    #[link_name = "pglCopyTexSubImage3D"]
    pub static mut pglCopyTexSubImage3D: Option<extern "system" fn(target: GLenum, level: GLint, xoffset: GLint, yoffset: GLint, zoffset: GLint, x: GLint, y: GLint, width: GLsizei, height: GLsizei)>;
    /// (gl_dynamic.h:408)
    #[link_name = "pglBlendEquationEXT"]
    pub static mut pglBlendEquationEXT: Option<extern "system" fn(a0: GLenum)>;
    /// (gl_dynamic.h:409)
    #[link_name = "pglStencilOpSeparate"]
    pub static mut pglStencilOpSeparate: Option<extern "system" fn(a0: GLenum, a1: GLenum, a2: GLenum, a3: GLenum)>;
    /// (gl_dynamic.h:410)
    #[link_name = "pglStencilFuncSeparate"]
    pub static mut pglStencilFuncSeparate: Option<extern "system" fn(a0: GLenum, a1: GLenum, a2: GLint, a3: GLuint)>;
    /// (gl_dynamic.h:411)
    #[link_name = "pglActiveStencilFaceEXT"]
    pub static mut pglActiveStencilFaceEXT: Option<extern "system" fn(a0: GLenum)>;
    /// (gl_dynamic.h:412)
    #[link_name = "pglVertexAttribPointerARB"]
    pub static mut pglVertexAttribPointerARB: Option<extern "system" fn(index: GLuint, size: GLint, r#type: GLenum, normalized: GLboolean, stride: GLsizei, pointer: *const GLvoid)>;
    /// (gl_dynamic.h:413)
    #[link_name = "pglEnableVertexAttribArrayARB"]
    pub static mut pglEnableVertexAttribArrayARB: Option<extern "system" fn(index: GLuint)>;
    /// (gl_dynamic.h:414)
    #[link_name = "pglDisableVertexAttribArrayARB"]
    pub static mut pglDisableVertexAttribArrayARB: Option<extern "system" fn(index: GLuint)>;
    /// (gl_dynamic.h:415)
    #[link_name = "pglBindAttribLocationARB"]
    pub static mut pglBindAttribLocationARB: Option<extern "system" fn(programObj: GLhandleARB, index: GLuint, name: *const GLcharARB)>;
    /// (gl_dynamic.h:416)
    #[link_name = "pglGetActiveAttribARB"]
    pub static mut pglGetActiveAttribARB: Option<extern "system" fn(programObj: GLhandleARB, index: GLuint, maxLength: GLsizei, length: *mut GLsizei, size: *mut GLint, r#type: *mut GLenum, name: *mut GLcharARB)>;
    /// (gl_dynamic.h:417)
    #[link_name = "pglGetAttribLocationARB"]
    pub static mut pglGetAttribLocationARB: Option<extern "system" fn(programObj: GLhandleARB, name: *const GLcharARB) -> GLint>;
    /// (gl_dynamic.h:418)
    #[link_name = "pglBindBufferARB"]
    pub static mut pglBindBufferARB: Option<extern "system" fn(target: GLenum, buffer: GLuint)>;
    /// (gl_dynamic.h:419)
    #[link_name = "pglDeleteBuffersARB"]
    pub static mut pglDeleteBuffersARB: Option<extern "system" fn(n: GLsizei, buffers: *const GLuint)>;
    /// (gl_dynamic.h:420)
    #[link_name = "pglGenBuffersARB"]
    pub static mut pglGenBuffersARB: Option<extern "system" fn(n: GLsizei, buffers: *mut GLuint)>;
    /// (gl_dynamic.h:421)
    #[link_name = "pglIsBufferARB"]
    pub static mut pglIsBufferARB: Option<extern "system" fn(buffer: GLuint) -> GLboolean>;
    /// (gl_dynamic.h:422)
    #[link_name = "pglMapBufferARB"]
    pub static mut pglMapBufferARB: Option<extern "system" fn(target: GLenum, access: GLenum) -> *mut GLvoid>;
    /// (gl_dynamic.h:423)
    #[link_name = "pglUnmapBufferARB"]
    pub static mut pglUnmapBufferARB: Option<extern "system" fn(target: GLenum) -> GLboolean>;
    /// (gl_dynamic.h:424)
    #[link_name = "pglBufferDataARB"]
    pub static mut pglBufferDataARB: Option<extern "system" fn(target: GLenum, size: GLsizeiptrARB, data: *const GLvoid, usage: GLenum)>;
    /// (gl_dynamic.h:425)
    #[link_name = "pglBufferSubDataARB"]
    pub static mut pglBufferSubDataARB: Option<extern "system" fn(target: GLenum, offset: GLintptrARB, size: GLsizeiptrARB, data: *const GLvoid)>;
    /// (gl_dynamic.h:426)
    #[link_name = "pglGenQueriesARB"]
    pub static mut pglGenQueriesARB: Option<extern "system" fn(n: GLsizei, ids: *mut GLuint)>;
    /// (gl_dynamic.h:427)
    #[link_name = "pglDeleteQueriesARB"]
    pub static mut pglDeleteQueriesARB: Option<extern "system" fn(n: GLsizei, ids: *const GLuint)>;
    /// (gl_dynamic.h:428)
    #[link_name = "pglIsQueryARB"]
    pub static mut pglIsQueryARB: Option<extern "system" fn(id: GLuint) -> GLboolean>;
    /// (gl_dynamic.h:429)
    #[link_name = "pglBeginQueryARB"]
    pub static mut pglBeginQueryARB: Option<extern "system" fn(target: GLenum, id: GLuint)>;
    /// (gl_dynamic.h:430)
    #[link_name = "pglEndQueryARB"]
    pub static mut pglEndQueryARB: Option<extern "system" fn(target: GLenum)>;
    /// (gl_dynamic.h:431)
    #[link_name = "pglGetQueryivARB"]
    pub static mut pglGetQueryivARB: Option<extern "system" fn(target: GLenum, pname: GLenum, params: *mut GLint)>;
    /// (gl_dynamic.h:432)
    #[link_name = "pglGetQueryObjectivARB"]
    pub static mut pglGetQueryObjectivARB: Option<extern "system" fn(id: GLuint, pname: GLenum, params: *mut GLint)>;
    /// (gl_dynamic.h:433)
    #[link_name = "pglGetQueryObjectuivARB"]
    pub static mut pglGetQueryObjectuivARB: Option<extern "system" fn(id: GLuint, pname: GLenum, params: *mut GLuint)>;
    /// (gl_dynamic.h:434)
    #[link_name = "pglSelectTextureSGIS"]
    pub static mut pglSelectTextureSGIS: Option<extern "system" fn(a0: GLenum)>;
    /// (gl_dynamic.h:435)
    #[link_name = "pglMTexCoord2fSGIS"]
    pub static mut pglMTexCoord2fSGIS: Option<extern "system" fn(a0: GLenum, a1: GLfloat, a2: GLfloat)>;
    /// (gl_dynamic.h:436)
    #[link_name = "pglSwapInterval"]
    pub static mut pglSwapInterval: Option<extern "system" fn(interval: core::ffi::c_int)>;
    /// (gl_dynamic.h:437) функция, а не указатель: объявлена как обычный прототип
    #[link_name = "pglGetProcAddress"]
    pub fn pglGetProcAddress(a0: *const GLubyte) -> *mut core::ffi::c_void;
    /// (gl_dynamic.h:439)
    #[link_name = "pglDebugMessageControlARB"]
    pub static mut pglDebugMessageControlARB: Option<extern "system" fn(source: GLenum, r#type: GLenum, severity: GLenum, count: GLsizei, ids: *const GLuint, enabled: GLboolean)>;
    /// (gl_dynamic.h:440)
    #[link_name = "pglDebugMessageInsertARB"]
    pub static mut pglDebugMessageInsertARB: Option<extern "system" fn(source: GLenum, r#type: GLenum, id: GLuint, severity: GLenum, length: GLsizei, buf: *const core::ffi::c_char)>;
    /// (gl_dynamic.h:441)
    #[link_name = "pglDebugMessageCallbackARB"]
    pub static mut pglDebugMessageCallbackARB: Option<extern "system" fn(callback: pglDebugProcARB, userParam: *mut core::ffi::c_void)>;
    /// (gl_dynamic.h:442)
    #[link_name = "pglGetDebugMessageLogARB"]
    pub static mut pglGetDebugMessageLogARB: Option<extern "system" fn(count: GLuint, bufsize: GLsizei, sources: *mut GLenum, types: *mut GLenum, ids: *mut GLuint, severities: *mut GLuint, lengths: *mut GLsizei, messageLog: *mut core::ffi::c_char) -> GLuint>;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gl_scalar_sizes() {
        assert_eq!(size_of::<GLenum>(), 4);
        assert_eq!(size_of::<GLfloat>(), 4);
        assert_eq!(size_of::<GLdouble>(), 8);
        assert_eq!(size_of::<GLboolean>(), 1);
        assert_eq!(size_of::<GLbyte>(), 1);
        assert_eq!(size_of::<GLshort>(), 2);
        assert_eq!(size_of::<GLint>(), 4);
        assert_eq!(size_of::<GLsizeiptrARB>(), size_of::<isize>());
        assert_eq!(size_of::<Option<extern "system" fn()> >(), size_of::<usize>());
    }
    #[test]
    fn debug_proc_is_fn_pointer() {
        let _none: Option<pglDebugProcARB> = None;
        assert_eq!(size_of::<pglDebugProcARB>(), size_of::<usize>());
    }
}
