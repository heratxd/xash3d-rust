//! Порт `xash3d/engine/client/gl_static.h` (872 строки) — статически
//! линкуемые прототипы функций OpenGL 1.x и расширений (`gl*`), вариант
//! `XASH_GL_STATIC` (подключается из `gl_export.h:775-776` вместо
//! `gl_dynamic.h`).
//!
//! В исходном заголовке НЕТ структур, констант, typedef-ов, тел функций
//! и `static inline`-данных/глобалов: только 430 прототипов (строки 5-436)
//! и 430 макросов `#define pglX glX` (строки 440-869, мангл 1:1 по порядку).
//! Поэтому здесь: `extern "C"`-блок с `pub fn gl*` (символы линкуются
//! напрямую с libGL, а не через таблицу указателей, как в gl_dynamic.h) и
//! `pub use glX as pglX;` — алиасы тех же айтемов, зеркалящие C-макросы
//! (отдельных обёрток/статиков pgl* в статическом варианте в C нет).
//!
//! Типы НЕ определены в gl_static.h: они приходят от предшествующего
//! включения gl_export.h (typedef-ы, строки 23-42 оригинала) — см. dedup-секцию.

#![allow(non_camel_case_types, non_snake_case, dead_code)]

// --- dedup: локальные GL-типы (канон — gl_export.h:23-41, заменить при дедупликации) ---
/// DEDUP(gl_export.h): C `uint`.
pub type GLenum = u32;
/// DEDUP(gl_export.h): C `byte` = `unsigned char`.
pub type GLboolean = u8;
pub type GLbitfield = u32;
/// DEDUP(gl_export.h): C `void`.
pub type GLvoid = core::ffi::c_void;
pub type GLbyte = i8;
pub type GLshort = i16;
pub type GLint = core::ffi::c_int;
pub type GLubyte = u8;
pub type GLushort = u16;
pub type GLuint = u32;
pub type GLsizei = i32;
pub type GLfloat = f32;
pub type GLclampf = f32;
pub type GLdouble = f64;
pub type GLclampd = f64;
/// ВНИМАНИЕ: в gl_export.h это `int`, не `intptr_t` — сохранено 1:1 как `i32` (как W3-B009; в W3-B008 — `isize`, при дедупликации выбрать одно).
pub type GLintptrARB = i32;
/// ВНИМАНИЕ: в gl_export.h это `int`, не `intptr_t` — сохранено 1:1 как `i32`.
pub type GLsizeiptrARB = i32;
/// DEDUP(gl_export.h): C `char` (платформенно-знаковый).
pub type GLcharARB = core::ffi::c_char;
pub type GLhandleARB = u32;

// --- Прототипы gl* (gl_static.h:5-436): прямая линковка с libGL ---
extern "C" {
    /// (gl_static.h:5)
    pub fn glGetError() -> GLenum;
    /// (gl_static.h:6)
    pub fn glGetString(name: GLenum) -> *const GLubyte;
    /// (gl_static.h:9)
    pub fn glAccum(op: GLenum, value: GLfloat);
    /// (gl_static.h:10)
    pub fn glAlphaFunc(func: GLenum, r#ref: GLclampf);
    /// (gl_static.h:11)
    pub fn glArrayElement(i: GLint);
    /// (gl_static.h:12)
    pub fn glBegin(mode: GLenum);
    /// (gl_static.h:13)
    pub fn glBindTexture(target: GLenum, texture: GLuint);
    /// (gl_static.h:14)
    pub fn glBitmap(width: GLsizei, height: GLsizei, xorig: GLfloat, yorig: GLfloat, xmove: GLfloat, ymove: GLfloat, bitmap: *const GLubyte);
    /// (gl_static.h:15)
    pub fn glBlendFunc(sfactor: GLenum, dfactor: GLenum);
    /// (gl_static.h:16)
    pub fn glCallList(list: GLuint);
    /// (gl_static.h:17)
    pub fn glCallLists(n: GLsizei, r#type: GLenum, lists: *const GLvoid);
    /// (gl_static.h:18)
    pub fn glClear(mask: GLbitfield);
    /// (gl_static.h:19)
    pub fn glClearAccum(red: GLfloat, green: GLfloat, blue: GLfloat, alpha: GLfloat);
    /// (gl_static.h:20)
    pub fn glClearColor(red: GLclampf, green: GLclampf, blue: GLclampf, alpha: GLclampf);
    /// (gl_static.h:21)
    pub fn glClearDepth(depth: GLclampd);
    /// (gl_static.h:22)
    pub fn glClearIndex(c: GLfloat);
    /// (gl_static.h:23)
    pub fn glClearStencil(s: GLint);
    /// (gl_static.h:24)
    pub fn glIsEnabled(cap: GLenum) -> GLboolean;
    /// (gl_static.h:25)
    pub fn glIsList(list: GLuint) -> GLboolean;
    /// (gl_static.h:26)
    pub fn glIsTexture(texture: GLuint) -> GLboolean;
    /// (gl_static.h:27)
    pub fn glClipPlane(plane: GLenum, equation: *const GLdouble);
    /// (gl_static.h:28)
    pub fn glColor3b(red: GLbyte, green: GLbyte, blue: GLbyte);
    /// (gl_static.h:29)
    pub fn glColor3bv(v: *const GLbyte);
    /// (gl_static.h:30)
    pub fn glColor3d(red: GLdouble, green: GLdouble, blue: GLdouble);
    /// (gl_static.h:31)
    pub fn glColor3dv(v: *const GLdouble);
    /// (gl_static.h:32)
    pub fn glColor3f(red: GLfloat, green: GLfloat, blue: GLfloat);
    /// (gl_static.h:33)
    pub fn glColor3fv(v: *const GLfloat);
    /// (gl_static.h:34)
    pub fn glColor3i(red: GLint, green: GLint, blue: GLint);
    /// (gl_static.h:35)
    pub fn glColor3iv(v: *const GLint);
    /// (gl_static.h:36)
    pub fn glColor3s(red: GLshort, green: GLshort, blue: GLshort);
    /// (gl_static.h:37)
    pub fn glColor3sv(v: *const GLshort);
    /// (gl_static.h:38)
    pub fn glColor3ub(red: GLubyte, green: GLubyte, blue: GLubyte);
    /// (gl_static.h:39)
    pub fn glColor3ubv(v: *const GLubyte);
    /// (gl_static.h:40)
    pub fn glColor3ui(red: GLuint, green: GLuint, blue: GLuint);
    /// (gl_static.h:41)
    pub fn glColor3uiv(v: *const GLuint);
    /// (gl_static.h:42)
    pub fn glColor3us(red: GLushort, green: GLushort, blue: GLushort);
    /// (gl_static.h:43)
    pub fn glColor3usv(v: *const GLushort);
    /// (gl_static.h:44)
    pub fn glColor4b(red: GLbyte, green: GLbyte, blue: GLbyte, alpha: GLbyte);
    /// (gl_static.h:45)
    pub fn glColor4bv(v: *const GLbyte);
    /// (gl_static.h:46)
    pub fn glColor4d(red: GLdouble, green: GLdouble, blue: GLdouble, alpha: GLdouble);
    /// (gl_static.h:47)
    pub fn glColor4dv(v: *const GLdouble);
    /// (gl_static.h:48)
    pub fn glColor4f(red: GLfloat, green: GLfloat, blue: GLfloat, alpha: GLfloat);
    /// (gl_static.h:49)
    pub fn glColor4fv(v: *const GLfloat);
    /// (gl_static.h:50)
    pub fn glColor4i(red: GLint, green: GLint, blue: GLint, alpha: GLint);
    /// (gl_static.h:51)
    pub fn glColor4iv(v: *const GLint);
    /// (gl_static.h:52)
    pub fn glColor4s(red: GLshort, green: GLshort, blue: GLshort, alpha: GLshort);
    /// (gl_static.h:53)
    pub fn glColor4sv(v: *const GLshort);
    /// (gl_static.h:54)
    pub fn glColor4ub(red: GLubyte, green: GLubyte, blue: GLubyte, alpha: GLubyte);
    /// (gl_static.h:55)
    pub fn glColor4ubv(v: *const GLubyte);
    /// (gl_static.h:56)
    pub fn glColor4ui(red: GLuint, green: GLuint, blue: GLuint, alpha: GLuint);
    /// (gl_static.h:57)
    pub fn glColor4uiv(v: *const GLuint);
    /// (gl_static.h:58)
    pub fn glColor4us(red: GLushort, green: GLushort, blue: GLushort, alpha: GLushort);
    /// (gl_static.h:59)
    pub fn glColor4usv(v: *const GLushort);
    /// (gl_static.h:60)
    pub fn glColorMask(red: GLboolean, green: GLboolean, blue: GLboolean, alpha: GLboolean);
    /// (gl_static.h:61)
    pub fn glColorMaterial(face: GLenum, mode: GLenum);
    /// (gl_static.h:62)
    pub fn glColorPointer(size: GLint, r#type: GLenum, stride: GLsizei, pointer: *const GLvoid);
    /// (gl_static.h:63)
    pub fn glCopyPixels(x: GLint, y: GLint, width: GLsizei, height: GLsizei, r#type: GLenum);
    /// (gl_static.h:64)
    pub fn glCopyTexImage1D(target: GLenum, level: GLint, internalFormat: GLenum, x: GLint, y: GLint, width: GLsizei, border: GLint);
    /// (gl_static.h:65)
    pub fn glCopyTexImage2D(target: GLenum, level: GLint, internalFormat: GLenum, x: GLint, y: GLint, width: GLsizei, height: GLsizei, border: GLint);
    /// (gl_static.h:66)
    pub fn glCopyTexSubImage1D(target: GLenum, level: GLint, xoffset: GLint, x: GLint, y: GLint, width: GLsizei);
    /// (gl_static.h:67)
    pub fn glCopyTexSubImage2D(target: GLenum, level: GLint, xoffset: GLint, yoffset: GLint, x: GLint, y: GLint, width: GLsizei, height: GLsizei);
    /// (gl_static.h:68)
    pub fn glCullFace(mode: GLenum);
    /// (gl_static.h:69)
    pub fn glDeleteLists(list: GLuint, range: GLsizei);
    /// (gl_static.h:70)
    pub fn glDeleteTextures(n: GLsizei, textures: *const GLuint);
    /// (gl_static.h:71)
    pub fn glDepthFunc(func: GLenum);
    /// (gl_static.h:72)
    pub fn glDepthMask(flag: GLboolean);
    /// (gl_static.h:73)
    pub fn glDepthRange(zNear: GLclampd, zFar: GLclampd);
    /// (gl_static.h:74)
    pub fn glDisable(cap: GLenum);
    /// (gl_static.h:75)
    pub fn glDisableClientState(array: GLenum);
    /// (gl_static.h:76)
    pub fn glDrawArrays(mode: GLenum, first: GLint, count: GLsizei);
    /// (gl_static.h:77)
    pub fn glDrawBuffer(mode: GLenum);
    /// (gl_static.h:78)
    pub fn glDrawElements(mode: GLenum, count: GLsizei, r#type: GLenum, indices: *const GLvoid);
    /// (gl_static.h:79)
    pub fn glDrawPixels(width: GLsizei, height: GLsizei, format: GLenum, r#type: GLenum, pixels: *const GLvoid);
    /// (gl_static.h:80)
    pub fn glEdgeFlag(flag: GLboolean);
    /// (gl_static.h:81)
    pub fn glEdgeFlagPointer(stride: GLsizei, pointer: *const GLvoid);
    /// (gl_static.h:82)
    pub fn glEdgeFlagv(flag: *const GLboolean);
    /// (gl_static.h:83)
    pub fn glEnable(cap: GLenum);
    /// (gl_static.h:84)
    pub fn glEnableClientState(array: GLenum);
    /// (gl_static.h:85)
    pub fn glEnd();
    /// (gl_static.h:86)
    pub fn glEndList();
    /// (gl_static.h:87)
    pub fn glEvalCoord1d(u: GLdouble);
    /// (gl_static.h:88)
    pub fn glEvalCoord1dv(u: *const GLdouble);
    /// (gl_static.h:89)
    pub fn glEvalCoord1f(u: GLfloat);
    /// (gl_static.h:90)
    pub fn glEvalCoord1fv(u: *const GLfloat);
    /// (gl_static.h:91)
    pub fn glEvalCoord2d(u: GLdouble, v: GLdouble);
    /// (gl_static.h:92)
    pub fn glEvalCoord2dv(u: *const GLdouble);
    /// (gl_static.h:93)
    pub fn glEvalCoord2f(u: GLfloat, v: GLfloat);
    /// (gl_static.h:94)
    pub fn glEvalCoord2fv(u: *const GLfloat);
    /// (gl_static.h:95)
    pub fn glEvalMesh1(mode: GLenum, i1: GLint, i2: GLint);
    /// (gl_static.h:96)
    pub fn glEvalMesh2(mode: GLenum, i1: GLint, i2: GLint, j1: GLint, j2: GLint);
    /// (gl_static.h:97)
    pub fn glEvalPoint1(i: GLint);
    /// (gl_static.h:98)
    pub fn glEvalPoint2(i: GLint, j: GLint);
    /// (gl_static.h:99)
    pub fn glFeedbackBuffer(size: GLsizei, r#type: GLenum, buffer: *mut GLfloat);
    /// (gl_static.h:100)
    pub fn glFinish();
    /// (gl_static.h:101)
    pub fn glFlush();
    /// (gl_static.h:102)
    pub fn glFogf(pname: GLenum, param: GLfloat);
    /// (gl_static.h:103)
    pub fn glFogfv(pname: GLenum, params: *const GLfloat);
    /// (gl_static.h:104)
    pub fn glFogi(pname: GLenum, param: GLint);
    /// (gl_static.h:105)
    pub fn glFogiv(pname: GLenum, params: *const GLint);
    /// (gl_static.h:106)
    pub fn glFrontFace(mode: GLenum);
    /// (gl_static.h:107)
    pub fn glFrustum(left: GLdouble, right: GLdouble, bottom: GLdouble, top: GLdouble, zNear: GLdouble, zFar: GLdouble);
    /// (gl_static.h:108)
    pub fn glGenTextures(n: GLsizei, textures: *mut GLuint);
    /// (gl_static.h:109)
    pub fn glGetBooleanv(pname: GLenum, params: *mut GLboolean);
    /// (gl_static.h:110)
    pub fn glGetClipPlane(plane: GLenum, equation: *mut GLdouble);
    /// (gl_static.h:111)
    pub fn glGetDoublev(pname: GLenum, params: *mut GLdouble);
    /// (gl_static.h:112)
    pub fn glGetFloatv(pname: GLenum, params: *mut GLfloat);
    /// (gl_static.h:113)
    pub fn glGetIntegerv(pname: GLenum, params: *mut GLint);
    /// (gl_static.h:114)
    pub fn glGetLightfv(light: GLenum, pname: GLenum, params: *mut GLfloat);
    /// (gl_static.h:115)
    pub fn glGetLightiv(light: GLenum, pname: GLenum, params: *mut GLint);
    /// (gl_static.h:116)
    pub fn glGetMapdv(target: GLenum, query: GLenum, v: *mut GLdouble);
    /// (gl_static.h:117)
    pub fn glGetMapfv(target: GLenum, query: GLenum, v: *mut GLfloat);
    /// (gl_static.h:118)
    pub fn glGetMapiv(target: GLenum, query: GLenum, v: *mut GLint);
    /// (gl_static.h:119)
    pub fn glGetMaterialfv(face: GLenum, pname: GLenum, params: *mut GLfloat);
    /// (gl_static.h:120)
    pub fn glGetMaterialiv(face: GLenum, pname: GLenum, params: *mut GLint);
    /// (gl_static.h:121)
    pub fn glGetPixelMapfv(map: GLenum, values: *mut GLfloat);
    /// (gl_static.h:122)
    pub fn glGetPixelMapuiv(map: GLenum, values: *mut GLuint);
    /// (gl_static.h:123)
    pub fn glGetPixelMapusv(map: GLenum, values: *mut GLushort);
    /// (gl_static.h:124)
    pub fn glGetPointerv(pname: GLenum, params: *mut *mut GLvoid);
    /// (gl_static.h:125)
    pub fn glGetPolygonStipple(mask: *mut GLubyte);
    /// (gl_static.h:126)
    pub fn glGetTexEnvfv(target: GLenum, pname: GLenum, params: *mut GLfloat);
    /// (gl_static.h:127)
    pub fn glGetTexEnviv(target: GLenum, pname: GLenum, params: *mut GLint);
    /// (gl_static.h:128)
    pub fn glGetTexGendv(coord: GLenum, pname: GLenum, params: *mut GLdouble);
    /// (gl_static.h:129)
    pub fn glGetTexGenfv(coord: GLenum, pname: GLenum, params: *mut GLfloat);
    /// (gl_static.h:130)
    pub fn glGetTexGeniv(coord: GLenum, pname: GLenum, params: *mut GLint);
    /// (gl_static.h:131)
    pub fn glGetTexImage(target: GLenum, level: GLint, format: GLenum, r#type: GLenum, pixels: *mut GLvoid);
    /// (gl_static.h:132)
    pub fn glGetTexLevelParameterfv(target: GLenum, level: GLint, pname: GLenum, params: *mut GLfloat);
    /// (gl_static.h:133)
    pub fn glGetTexLevelParameteriv(target: GLenum, level: GLint, pname: GLenum, params: *mut GLint);
    /// (gl_static.h:134)
    pub fn glGetTexParameterfv(target: GLenum, pname: GLenum, params: *mut GLfloat);
    /// (gl_static.h:135)
    pub fn glGetTexParameteriv(target: GLenum, pname: GLenum, params: *mut GLint);
    /// (gl_static.h:136)
    pub fn glHint(target: GLenum, mode: GLenum);
    /// (gl_static.h:137)
    pub fn glIndexMask(mask: GLuint);
    /// (gl_static.h:138)
    pub fn glIndexPointer(r#type: GLenum, stride: GLsizei, pointer: *const GLvoid);
    /// (gl_static.h:139)
    pub fn glIndexd(c: GLdouble);
    /// (gl_static.h:140)
    pub fn glIndexdv(c: *const GLdouble);
    /// (gl_static.h:141)
    pub fn glIndexf(c: GLfloat);
    /// (gl_static.h:142)
    pub fn glIndexfv(c: *const GLfloat);
    /// (gl_static.h:143)
    pub fn glIndexi(c: GLint);
    /// (gl_static.h:144)
    pub fn glIndexiv(c: *const GLint);
    /// (gl_static.h:145)
    pub fn glIndexs(c: GLshort);
    /// (gl_static.h:146)
    pub fn glIndexsv(c: *const GLshort);
    /// (gl_static.h:147)
    pub fn glIndexub(c: GLubyte);
    /// (gl_static.h:148)
    pub fn glIndexubv(c: *const GLubyte);
    /// (gl_static.h:149)
    pub fn glInitNames();
    /// (gl_static.h:150)
    pub fn glInterleavedArrays(format: GLenum, stride: GLsizei, pointer: *const GLvoid);
    /// (gl_static.h:151)
    pub fn glLightModelf(pname: GLenum, param: GLfloat);
    /// (gl_static.h:152)
    pub fn glLightModelfv(pname: GLenum, params: *const GLfloat);
    /// (gl_static.h:153)
    pub fn glLightModeli(pname: GLenum, param: GLint);
    /// (gl_static.h:154)
    pub fn glLightModeliv(pname: GLenum, params: *const GLint);
    /// (gl_static.h:155)
    pub fn glLightf(light: GLenum, pname: GLenum, param: GLfloat);
    /// (gl_static.h:156)
    pub fn glLightfv(light: GLenum, pname: GLenum, params: *const GLfloat);
    /// (gl_static.h:157)
    pub fn glLighti(light: GLenum, pname: GLenum, param: GLint);
    /// (gl_static.h:158)
    pub fn glLightiv(light: GLenum, pname: GLenum, params: *const GLint);
    /// (gl_static.h:159)
    pub fn glLineStipple(factor: GLint, pattern: GLushort);
    /// (gl_static.h:160)
    pub fn glLineWidth(width: GLfloat);
    /// (gl_static.h:161)
    pub fn glListBase(base: GLuint);
    /// (gl_static.h:162)
    pub fn glLoadIdentity();
    /// (gl_static.h:163)
    pub fn glLoadMatrixd(m: *const GLdouble);
    /// (gl_static.h:164)
    pub fn glLoadMatrixf(m: *const GLfloat);
    /// (gl_static.h:165)
    pub fn glLoadName(name: GLuint);
    /// (gl_static.h:166)
    pub fn glLogicOp(opcode: GLenum);
    /// (gl_static.h:167)
    pub fn glMap1d(target: GLenum, u1: GLdouble, u2: GLdouble, stride: GLint, order: GLint, points: *const GLdouble);
    /// (gl_static.h:168)
    pub fn glMap1f(target: GLenum, u1: GLfloat, u2: GLfloat, stride: GLint, order: GLint, points: *const GLfloat);
    /// (gl_static.h:169)
    pub fn glMap2d(target: GLenum, u1: GLdouble, u2: GLdouble, ustride: GLint, uorder: GLint, v1: GLdouble, v2: GLdouble, vstride: GLint, vorder: GLint, points: *const GLdouble);
    /// (gl_static.h:170)
    pub fn glMap2f(target: GLenum, u1: GLfloat, u2: GLfloat, ustride: GLint, uorder: GLint, v1: GLfloat, v2: GLfloat, vstride: GLint, vorder: GLint, points: *const GLfloat);
    /// (gl_static.h:171)
    pub fn glMapGrid1d(un: GLint, u1: GLdouble, u2: GLdouble);
    /// (gl_static.h:172)
    pub fn glMapGrid1f(un: GLint, u1: GLfloat, u2: GLfloat);
    /// (gl_static.h:173)
    pub fn glMapGrid2d(un: GLint, u1: GLdouble, u2: GLdouble, vn: GLint, v1: GLdouble, v2: GLdouble);
    /// (gl_static.h:174)
    pub fn glMapGrid2f(un: GLint, u1: GLfloat, u2: GLfloat, vn: GLint, v1: GLfloat, v2: GLfloat);
    /// (gl_static.h:175)
    pub fn glMaterialf(face: GLenum, pname: GLenum, param: GLfloat);
    /// (gl_static.h:176)
    pub fn glMaterialfv(face: GLenum, pname: GLenum, params: *const GLfloat);
    /// (gl_static.h:177)
    pub fn glMateriali(face: GLenum, pname: GLenum, param: GLint);
    /// (gl_static.h:178)
    pub fn glMaterialiv(face: GLenum, pname: GLenum, params: *const GLint);
    /// (gl_static.h:179)
    pub fn glMatrixMode(mode: GLenum);
    /// (gl_static.h:180)
    pub fn glMultMatrixd(m: *const GLdouble);
    /// (gl_static.h:181)
    pub fn glMultMatrixf(m: *const GLfloat);
    /// (gl_static.h:182)
    pub fn glNewList(list: GLuint, mode: GLenum);
    /// (gl_static.h:183)
    pub fn glNormal3b(nx: GLbyte, ny: GLbyte, nz: GLbyte);
    /// (gl_static.h:184)
    pub fn glNormal3bv(v: *const GLbyte);
    /// (gl_static.h:185)
    pub fn glNormal3d(nx: GLdouble, ny: GLdouble, nz: GLdouble);
    /// (gl_static.h:186)
    pub fn glNormal3dv(v: *const GLdouble);
    /// (gl_static.h:187)
    pub fn glNormal3f(nx: GLfloat, ny: GLfloat, nz: GLfloat);
    /// (gl_static.h:188)
    pub fn glNormal3fv(v: *const GLfloat);
    /// (gl_static.h:189)
    pub fn glNormal3i(nx: GLint, ny: GLint, nz: GLint);
    /// (gl_static.h:190)
    pub fn glNormal3iv(v: *const GLint);
    /// (gl_static.h:191)
    pub fn glNormal3s(nx: GLshort, ny: GLshort, nz: GLshort);
    /// (gl_static.h:192)
    pub fn glNormal3sv(v: *const GLshort);
    /// (gl_static.h:193)
    pub fn glNormalPointer(r#type: GLenum, stride: GLsizei, pointer: *const GLvoid);
    /// (gl_static.h:194)
    pub fn glOrtho(left: GLdouble, right: GLdouble, bottom: GLdouble, top: GLdouble, zNear: GLdouble, zFar: GLdouble);
    /// (gl_static.h:195)
    pub fn glPassThrough(token: GLfloat);
    /// (gl_static.h:196)
    pub fn glPixelMapfv(map: GLenum, mapsize: GLsizei, values: *const GLfloat);
    /// (gl_static.h:197)
    pub fn glPixelMapuiv(map: GLenum, mapsize: GLsizei, values: *const GLuint);
    /// (gl_static.h:198)
    pub fn glPixelMapusv(map: GLenum, mapsize: GLsizei, values: *const GLushort);
    /// (gl_static.h:199)
    pub fn glPixelStoref(pname: GLenum, param: GLfloat);
    /// (gl_static.h:200)
    pub fn glPixelStorei(pname: GLenum, param: GLint);
    /// (gl_static.h:201)
    pub fn glPixelTransferf(pname: GLenum, param: GLfloat);
    /// (gl_static.h:202)
    pub fn glPixelTransferi(pname: GLenum, param: GLint);
    /// (gl_static.h:203)
    pub fn glPixelZoom(xfactor: GLfloat, yfactor: GLfloat);
    /// (gl_static.h:204)
    pub fn glPointSize(size: GLfloat);
    /// (gl_static.h:205)
    pub fn glPolygonMode(face: GLenum, mode: GLenum);
    /// (gl_static.h:206)
    pub fn glPolygonOffset(factor: GLfloat, units: GLfloat);
    /// (gl_static.h:207)
    pub fn glPolygonStipple(mask: *const GLubyte);
    /// (gl_static.h:208)
    pub fn glPopAttrib();
    /// (gl_static.h:209)
    pub fn glPopClientAttrib();
    /// (gl_static.h:210)
    pub fn glPopMatrix();
    /// (gl_static.h:211)
    pub fn glPopName();
    /// (gl_static.h:212)
    pub fn glPushAttrib(mask: GLbitfield);
    /// (gl_static.h:213)
    pub fn glPushClientAttrib(mask: GLbitfield);
    /// (gl_static.h:214)
    pub fn glPushMatrix();
    /// (gl_static.h:215)
    pub fn glPushName(name: GLuint);
    /// (gl_static.h:216)
    pub fn glRasterPos2d(x: GLdouble, y: GLdouble);
    /// (gl_static.h:217)
    pub fn glRasterPos2dv(v: *const GLdouble);
    /// (gl_static.h:218)
    pub fn glRasterPos2f(x: GLfloat, y: GLfloat);
    /// (gl_static.h:219)
    pub fn glRasterPos2fv(v: *const GLfloat);
    /// (gl_static.h:220)
    pub fn glRasterPos2i(x: GLint, y: GLint);
    /// (gl_static.h:221)
    pub fn glRasterPos2iv(v: *const GLint);
    /// (gl_static.h:222)
    pub fn glRasterPos2s(x: GLshort, y: GLshort);
    /// (gl_static.h:223)
    pub fn glRasterPos2sv(v: *const GLshort);
    /// (gl_static.h:224)
    pub fn glRasterPos3d(x: GLdouble, y: GLdouble, z: GLdouble);
    /// (gl_static.h:225)
    pub fn glRasterPos3dv(v: *const GLdouble);
    /// (gl_static.h:226)
    pub fn glRasterPos3f(x: GLfloat, y: GLfloat, z: GLfloat);
    /// (gl_static.h:227)
    pub fn glRasterPos3fv(v: *const GLfloat);
    /// (gl_static.h:228)
    pub fn glRasterPos3i(x: GLint, y: GLint, z: GLint);
    /// (gl_static.h:229)
    pub fn glRasterPos3iv(v: *const GLint);
    /// (gl_static.h:230)
    pub fn glRasterPos3s(x: GLshort, y: GLshort, z: GLshort);
    /// (gl_static.h:231)
    pub fn glRasterPos3sv(v: *const GLshort);
    /// (gl_static.h:232)
    pub fn glRasterPos4d(x: GLdouble, y: GLdouble, z: GLdouble, w: GLdouble);
    /// (gl_static.h:233)
    pub fn glRasterPos4dv(v: *const GLdouble);
    /// (gl_static.h:234)
    pub fn glRasterPos4f(x: GLfloat, y: GLfloat, z: GLfloat, w: GLfloat);
    /// (gl_static.h:235)
    pub fn glRasterPos4fv(v: *const GLfloat);
    /// (gl_static.h:236)
    pub fn glRasterPos4i(x: GLint, y: GLint, z: GLint, w: GLint);
    /// (gl_static.h:237)
    pub fn glRasterPos4iv(v: *const GLint);
    /// (gl_static.h:238)
    pub fn glRasterPos4s(x: GLshort, y: GLshort, z: GLshort, w: GLshort);
    /// (gl_static.h:239)
    pub fn glRasterPos4sv(v: *const GLshort);
    /// (gl_static.h:240)
    pub fn glReadBuffer(mode: GLenum);
    /// (gl_static.h:241)
    pub fn glReadPixels(x: GLint, y: GLint, width: GLsizei, height: GLsizei, format: GLenum, r#type: GLenum, pixels: *mut GLvoid);
    /// (gl_static.h:242)
    pub fn glRectd(x1: GLdouble, y1: GLdouble, x2: GLdouble, y2: GLdouble);
    /// (gl_static.h:243)
    pub fn glRectdv(v1: *const GLdouble, v2: *const GLdouble);
    /// (gl_static.h:244)
    pub fn glRectf(x1: GLfloat, y1: GLfloat, x2: GLfloat, y2: GLfloat);
    /// (gl_static.h:245)
    pub fn glRectfv(v1: *const GLfloat, v2: *const GLfloat);
    /// (gl_static.h:246)
    pub fn glRecti(x1: GLint, y1: GLint, x2: GLint, y2: GLint);
    /// (gl_static.h:247)
    pub fn glRectiv(v1: *const GLint, v2: *const GLint);
    /// (gl_static.h:248)
    pub fn glRects(x1: GLshort, y1: GLshort, x2: GLshort, y2: GLshort);
    /// (gl_static.h:249)
    pub fn glRectsv(v1: *const GLshort, v2: *const GLshort);
    /// (gl_static.h:250)
    pub fn glRotated(angle: GLdouble, x: GLdouble, y: GLdouble, z: GLdouble);
    /// (gl_static.h:251)
    pub fn glRotatef(angle: GLfloat, x: GLfloat, y: GLfloat, z: GLfloat);
    /// (gl_static.h:252)
    pub fn glScaled(x: GLdouble, y: GLdouble, z: GLdouble);
    /// (gl_static.h:253)
    pub fn glScalef(x: GLfloat, y: GLfloat, z: GLfloat);
    /// (gl_static.h:254)
    pub fn glScissor(x: GLint, y: GLint, width: GLsizei, height: GLsizei);
    /// (gl_static.h:255)
    pub fn glSelectBuffer(size: GLsizei, buffer: *mut GLuint);
    /// (gl_static.h:256)
    pub fn glShadeModel(mode: GLenum);
    /// (gl_static.h:257)
    pub fn glStencilFunc(func: GLenum, r#ref: GLint, mask: GLuint);
    /// (gl_static.h:258)
    pub fn glStencilMask(mask: GLuint);
    /// (gl_static.h:259)
    pub fn glStencilOp(fail: GLenum, zfail: GLenum, zpass: GLenum);
    /// (gl_static.h:260)
    pub fn glTexCoord1d(s: GLdouble);
    /// (gl_static.h:261)
    pub fn glTexCoord1dv(v: *const GLdouble);
    /// (gl_static.h:262)
    pub fn glTexCoord1f(s: GLfloat);
    /// (gl_static.h:263)
    pub fn glTexCoord1fv(v: *const GLfloat);
    /// (gl_static.h:264)
    pub fn glTexCoord1i(s: GLint);
    /// (gl_static.h:265)
    pub fn glTexCoord1iv(v: *const GLint);
    /// (gl_static.h:266)
    pub fn glTexCoord1s(s: GLshort);
    /// (gl_static.h:267)
    pub fn glTexCoord1sv(v: *const GLshort);
    /// (gl_static.h:268)
    pub fn glTexCoord2d(s: GLdouble, t: GLdouble);
    /// (gl_static.h:269)
    pub fn glTexCoord2dv(v: *const GLdouble);
    /// (gl_static.h:270)
    pub fn glTexCoord2f(s: GLfloat, t: GLfloat);
    /// (gl_static.h:271)
    pub fn glTexCoord2fv(v: *const GLfloat);
    /// (gl_static.h:272)
    pub fn glTexCoord2i(s: GLint, t: GLint);
    /// (gl_static.h:273)
    pub fn glTexCoord2iv(v: *const GLint);
    /// (gl_static.h:274)
    pub fn glTexCoord2s(s: GLshort, t: GLshort);
    /// (gl_static.h:275)
    pub fn glTexCoord2sv(v: *const GLshort);
    /// (gl_static.h:276)
    pub fn glTexCoord3d(s: GLdouble, t: GLdouble, r: GLdouble);
    /// (gl_static.h:277)
    pub fn glTexCoord3dv(v: *const GLdouble);
    /// (gl_static.h:278)
    pub fn glTexCoord3f(s: GLfloat, t: GLfloat, r: GLfloat);
    /// (gl_static.h:279)
    pub fn glTexCoord3fv(v: *const GLfloat);
    /// (gl_static.h:280)
    pub fn glTexCoord3i(s: GLint, t: GLint, r: GLint);
    /// (gl_static.h:281)
    pub fn glTexCoord3iv(v: *const GLint);
    /// (gl_static.h:282)
    pub fn glTexCoord3s(s: GLshort, t: GLshort, r: GLshort);
    /// (gl_static.h:283)
    pub fn glTexCoord3sv(v: *const GLshort);
    /// (gl_static.h:284)
    pub fn glTexCoord4d(s: GLdouble, t: GLdouble, r: GLdouble, q: GLdouble);
    /// (gl_static.h:285)
    pub fn glTexCoord4dv(v: *const GLdouble);
    /// (gl_static.h:286)
    pub fn glTexCoord4f(s: GLfloat, t: GLfloat, r: GLfloat, q: GLfloat);
    /// (gl_static.h:287)
    pub fn glTexCoord4fv(v: *const GLfloat);
    /// (gl_static.h:288)
    pub fn glTexCoord4i(s: GLint, t: GLint, r: GLint, q: GLint);
    /// (gl_static.h:289)
    pub fn glTexCoord4iv(v: *const GLint);
    /// (gl_static.h:290)
    pub fn glTexCoord4s(s: GLshort, t: GLshort, r: GLshort, q: GLshort);
    /// (gl_static.h:291)
    pub fn glTexCoord4sv(v: *const GLshort);
    /// (gl_static.h:292)
    pub fn glTexCoordPointer(size: GLint, r#type: GLenum, stride: GLsizei, pointer: *const GLvoid);
    /// (gl_static.h:293)
    pub fn glTexEnvf(target: GLenum, pname: GLenum, param: GLfloat);
    /// (gl_static.h:294)
    pub fn glTexEnvfv(target: GLenum, pname: GLenum, params: *const GLfloat);
    /// (gl_static.h:295)
    pub fn glTexEnvi(target: GLenum, pname: GLenum, param: GLint);
    /// (gl_static.h:296)
    pub fn glTexEnviv(target: GLenum, pname: GLenum, params: *const GLint);
    /// (gl_static.h:297)
    pub fn glTexGend(coord: GLenum, pname: GLenum, param: GLdouble);
    /// (gl_static.h:298)
    pub fn glTexGendv(coord: GLenum, pname: GLenum, params: *const GLdouble);
    /// (gl_static.h:299)
    pub fn glTexGenf(coord: GLenum, pname: GLenum, param: GLfloat);
    /// (gl_static.h:300)
    pub fn glTexGenfv(coord: GLenum, pname: GLenum, params: *const GLfloat);
    /// (gl_static.h:301)
    pub fn glTexGeni(coord: GLenum, pname: GLenum, param: GLint);
    /// (gl_static.h:302)
    pub fn glTexGeniv(coord: GLenum, pname: GLenum, params: *const GLint);
    /// (gl_static.h:303)
    pub fn glTexImage1D(target: GLenum, level: GLint, internalformat: GLint, width: GLsizei, border: GLint, format: GLenum, r#type: GLenum, pixels: *const GLvoid);
    /// (gl_static.h:304)
    pub fn glTexImage2D(target: GLenum, level: GLint, internalformat: GLint, width: GLsizei, height: GLsizei, border: GLint, format: GLenum, r#type: GLenum, pixels: *const GLvoid);
    /// (gl_static.h:305)
    pub fn glTexParameterf(target: GLenum, pname: GLenum, param: GLfloat);
    /// (gl_static.h:306)
    pub fn glTexParameterfv(target: GLenum, pname: GLenum, params: *const GLfloat);
    /// (gl_static.h:307)
    pub fn glTexParameteri(target: GLenum, pname: GLenum, param: GLint);
    /// (gl_static.h:308)
    pub fn glTexParameteriv(target: GLenum, pname: GLenum, params: *const GLint);
    /// (gl_static.h:309)
    pub fn glTexSubImage1D(target: GLenum, level: GLint, xoffset: GLint, width: GLsizei, format: GLenum, r#type: GLenum, pixels: *const GLvoid);
    /// (gl_static.h:310)
    pub fn glTexSubImage2D(target: GLenum, level: GLint, xoffset: GLint, yoffset: GLint, width: GLsizei, height: GLsizei, format: GLenum, r#type: GLenum, pixels: *const GLvoid);
    /// (gl_static.h:311)
    pub fn glTranslated(x: GLdouble, y: GLdouble, z: GLdouble);
    /// (gl_static.h:312)
    pub fn glTranslatef(x: GLfloat, y: GLfloat, z: GLfloat);
    /// (gl_static.h:313)
    pub fn glVertex2d(x: GLdouble, y: GLdouble);
    /// (gl_static.h:314)
    pub fn glVertex2dv(v: *const GLdouble);
    /// (gl_static.h:315)
    pub fn glVertex2f(x: GLfloat, y: GLfloat);
    /// (gl_static.h:316)
    pub fn glVertex2fv(v: *const GLfloat);
    /// (gl_static.h:317)
    pub fn glVertex2i(x: GLint, y: GLint);
    /// (gl_static.h:318)
    pub fn glVertex2iv(v: *const GLint);
    /// (gl_static.h:319)
    pub fn glVertex2s(x: GLshort, y: GLshort);
    /// (gl_static.h:320)
    pub fn glVertex2sv(v: *const GLshort);
    /// (gl_static.h:321)
    pub fn glVertex3d(x: GLdouble, y: GLdouble, z: GLdouble);
    /// (gl_static.h:322)
    pub fn glVertex3dv(v: *const GLdouble);
    /// (gl_static.h:323)
    pub fn glVertex3f(x: GLfloat, y: GLfloat, z: GLfloat);
    /// (gl_static.h:324)
    pub fn glVertex3fv(v: *const GLfloat);
    /// (gl_static.h:325)
    pub fn glVertex3i(x: GLint, y: GLint, z: GLint);
    /// (gl_static.h:326)
    pub fn glVertex3iv(v: *const GLint);
    /// (gl_static.h:327)
    pub fn glVertex3s(x: GLshort, y: GLshort, z: GLshort);
    /// (gl_static.h:328)
    pub fn glVertex3sv(v: *const GLshort);
    /// (gl_static.h:329)
    pub fn glVertex4d(x: GLdouble, y: GLdouble, z: GLdouble, w: GLdouble);
    /// (gl_static.h:330)
    pub fn glVertex4dv(v: *const GLdouble);
    /// (gl_static.h:331)
    pub fn glVertex4f(x: GLfloat, y: GLfloat, z: GLfloat, w: GLfloat);
    /// (gl_static.h:332)
    pub fn glVertex4fv(v: *const GLfloat);
    /// (gl_static.h:333)
    pub fn glVertex4i(x: GLint, y: GLint, z: GLint, w: GLint);
    /// (gl_static.h:334)
    pub fn glVertex4iv(v: *const GLint);
    /// (gl_static.h:335)
    pub fn glVertex4s(x: GLshort, y: GLshort, z: GLshort, w: GLshort);
    /// (gl_static.h:336)
    pub fn glVertex4sv(v: *const GLshort);
    /// (gl_static.h:337)
    pub fn glVertexPointer(size: GLint, r#type: GLenum, stride: GLsizei, pointer: *const GLvoid);
    /// (gl_static.h:338)
    pub fn glViewport(x: GLint, y: GLint, width: GLsizei, height: GLsizei);
    /// (gl_static.h:339)
    pub fn glPointParameterfEXT(param: GLenum, value: GLfloat);
    /// (gl_static.h:340)
    pub fn glPointParameterfvEXT(param: GLenum, value: *const GLfloat);
    /// (gl_static.h:341)
    pub fn glLockArraysEXT(a0: core::ffi::c_int, a1: core::ffi::c_int);
    /// (gl_static.h:342)
    pub fn glUnlockArraysEXT();
    /// (gl_static.h:343)
    pub fn glActiveTextureARB(a0: GLenum);
    /// (gl_static.h:344)
    pub fn glClientActiveTextureARB(a0: GLenum);
    /// (gl_static.h:345)
    pub fn glGetCompressedTexImage(target: GLenum, lod: GLint, data: *const GLvoid);
    /// (gl_static.h:346)
    pub fn glDrawRangeElements(mode: GLenum, start: GLuint, end: GLuint, count: GLsizei, r#type: GLenum, indices: *const GLvoid);
    /// (gl_static.h:347)
    pub fn glDrawRangeElementsEXT(mode: GLenum, start: GLuint, end: GLuint, count: GLsizei, r#type: GLenum, indices: *const GLvoid);
    /// (gl_static.h:348)
    pub fn glMultiTexCoord1f(a0: GLenum, a1: GLfloat);
    /// (gl_static.h:349)
    pub fn glMultiTexCoord2f(a0: GLenum, a1: GLfloat, a2: GLfloat);
    /// (gl_static.h:350)
    pub fn glMultiTexCoord3f(a0: GLenum, a1: GLfloat, a2: GLfloat, a3: GLfloat);
    /// (gl_static.h:351)
    pub fn glMultiTexCoord4f(a0: GLenum, a1: GLfloat, a2: GLfloat, a3: GLfloat, a4: GLfloat);
    /// (gl_static.h:352)
    pub fn glActiveTexture(a0: GLenum);
    /// (gl_static.h:353)
    pub fn glClientActiveTexture(a0: GLenum);
    /// (gl_static.h:354)
    pub fn glCompressedTexImage3DARB(target: GLenum, level: GLint, internalformat: GLenum, width: GLsizei, height: GLsizei, depth: GLsizei, border: GLint, imageSize: GLsizei, data: *const GLvoid);
    /// (gl_static.h:355)
    pub fn glCompressedTexImage2DARB(target: GLenum, level: GLint, internalformat: GLenum, width: GLsizei, height: GLsizei, border: GLint, imageSize: GLsizei, data: *const GLvoid);
    /// (gl_static.h:356)
    pub fn glCompressedTexImage1DARB(target: GLenum, level: GLint, internalformat: GLenum, width: GLsizei, border: GLint, imageSize: GLsizei, data: *const GLvoid);
    /// (gl_static.h:357)
    pub fn glCompressedTexSubImage3DARB(target: GLenum, level: GLint, xoffset: GLint, yoffset: GLint, zoffset: GLint, width: GLsizei, height: GLsizei, depth: GLsizei, format: GLenum, imageSize: GLsizei, data: *const GLvoid);
    /// (gl_static.h:358)
    pub fn glCompressedTexSubImage2DARB(target: GLenum, level: GLint, xoffset: GLint, yoffset: GLint, width: GLsizei, height: GLsizei, format: GLenum, imageSize: GLsizei, data: *const GLvoid);
    /// (gl_static.h:359)
    pub fn glCompressedTexSubImage1DARB(target: GLenum, level: GLint, xoffset: GLint, width: GLsizei, format: GLenum, imageSize: GLsizei, data: *const GLvoid);
    /// (gl_static.h:360)
    pub fn glDeleteObjectARB(obj: GLhandleARB);
    /// (gl_static.h:361)
    pub fn glGetHandleARB(pname: GLenum) -> GLhandleARB;
    /// (gl_static.h:362)
    pub fn glDetachObjectARB(containerObj: GLhandleARB, attachedObj: GLhandleARB);
    /// (gl_static.h:363)
    pub fn glCreateShaderObjectARB(shaderType: GLenum) -> GLhandleARB;
    /// (gl_static.h:364)
    pub fn glShaderSourceARB(shaderObj: GLhandleARB, count: GLsizei, string: *const *const GLcharARB, length: *const GLint);
    /// (gl_static.h:365)
    pub fn glCompileShaderARB(shaderObj: GLhandleARB);
    /// (gl_static.h:366)
    pub fn glCreateProgramObjectARB() -> GLhandleARB;
    /// (gl_static.h:367)
    pub fn glAttachObjectARB(containerObj: GLhandleARB, obj: GLhandleARB);
    /// (gl_static.h:368)
    pub fn glLinkProgramARB(programObj: GLhandleARB);
    /// (gl_static.h:369)
    pub fn glUseProgramObjectARB(programObj: GLhandleARB);
    /// (gl_static.h:370)
    pub fn glValidateProgramARB(programObj: GLhandleARB);
    /// (gl_static.h:371)
    pub fn glBindProgramARB(target: GLenum, program: GLuint);
    /// (gl_static.h:372)
    pub fn glDeleteProgramsARB(n: GLsizei, programs: *const GLuint);
    /// (gl_static.h:373)
    pub fn glGenProgramsARB(n: GLsizei, programs: *mut GLuint);
    /// (gl_static.h:374)
    pub fn glProgramStringARB(target: GLenum, format: GLenum, len: GLsizei, string: *const GLvoid);
    /// (gl_static.h:375)
    pub fn glProgramEnvParameter4fARB(target: GLenum, index: GLuint, x: GLfloat, y: GLfloat, z: GLfloat, w: GLfloat);
    /// (gl_static.h:376)
    pub fn glProgramLocalParameter4fARB(target: GLenum, index: GLuint, x: GLfloat, y: GLfloat, z: GLfloat, w: GLfloat);
    /// (gl_static.h:377)
    pub fn glUniform1fARB(location: GLint, v0: GLfloat);
    /// (gl_static.h:378)
    pub fn glUniform2fARB(location: GLint, v0: GLfloat, v1: GLfloat);
    /// (gl_static.h:379)
    pub fn glUniform3fARB(location: GLint, v0: GLfloat, v1: GLfloat, v2: GLfloat);
    /// (gl_static.h:380)
    pub fn glUniform4fARB(location: GLint, v0: GLfloat, v1: GLfloat, v2: GLfloat, v3: GLfloat);
    /// (gl_static.h:381)
    pub fn glUniform1iARB(location: GLint, v0: GLint);
    /// (gl_static.h:382)
    pub fn glUniform2iARB(location: GLint, v0: GLint, v1: GLint);
    /// (gl_static.h:383)
    pub fn glUniform3iARB(location: GLint, v0: GLint, v1: GLint, v2: GLint);
    /// (gl_static.h:384)
    pub fn glUniform4iARB(location: GLint, v0: GLint, v1: GLint, v2: GLint, v3: GLint);
    /// (gl_static.h:385)
    pub fn glUniform1fvARB(location: GLint, count: GLsizei, value: *const GLfloat);
    /// (gl_static.h:386)
    pub fn glUniform2fvARB(location: GLint, count: GLsizei, value: *const GLfloat);
    /// (gl_static.h:387)
    pub fn glUniform3fvARB(location: GLint, count: GLsizei, value: *const GLfloat);
    /// (gl_static.h:388)
    pub fn glUniform4fvARB(location: GLint, count: GLsizei, value: *const GLfloat);
    /// (gl_static.h:389)
    pub fn glUniform1ivARB(location: GLint, count: GLsizei, value: *const GLint);
    /// (gl_static.h:390)
    pub fn glUniform2ivARB(location: GLint, count: GLsizei, value: *const GLint);
    /// (gl_static.h:391)
    pub fn glUniform3ivARB(location: GLint, count: GLsizei, value: *const GLint);
    /// (gl_static.h:392)
    pub fn glUniform4ivARB(location: GLint, count: GLsizei, value: *const GLint);
    /// (gl_static.h:393)
    pub fn glUniformMatrix2fvARB(location: GLint, count: GLsizei, transpose: GLboolean, value: *const GLfloat);
    /// (gl_static.h:394)
    pub fn glUniformMatrix3fvARB(location: GLint, count: GLsizei, transpose: GLboolean, value: *const GLfloat);
    /// (gl_static.h:395)
    pub fn glUniformMatrix4fvARB(location: GLint, count: GLsizei, transpose: GLboolean, value: *const GLfloat);
    /// (gl_static.h:396)
    pub fn glGetObjectParameterfvARB(obj: GLhandleARB, pname: GLenum, params: *mut GLfloat);
    /// (gl_static.h:397)
    pub fn glGetObjectParameterivARB(obj: GLhandleARB, pname: GLenum, params: *mut GLint);
    /// (gl_static.h:398)
    pub fn glGetInfoLogARB(obj: GLhandleARB, maxLength: GLsizei, length: *mut GLsizei, infoLog: *mut GLcharARB);
    /// (gl_static.h:399)
    pub fn glGetAttachedObjectsARB(containerObj: GLhandleARB, maxCount: GLsizei, count: *mut GLsizei, obj: *mut GLhandleARB);
    /// (gl_static.h:400)
    pub fn glGetUniformLocationARB(programObj: GLhandleARB, name: *const GLcharARB) -> GLint;
    /// (gl_static.h:401)
    pub fn glGetActiveUniformARB(programObj: GLhandleARB, index: GLuint, maxLength: GLsizei, length: *mut GLsizei, size: *mut GLint, r#type: *mut GLenum, name: *mut GLcharARB);
    /// (gl_static.h:402)
    pub fn glGetUniformfvARB(programObj: GLhandleARB, location: GLint, params: *mut GLfloat);
    /// (gl_static.h:403)
    pub fn glGetUniformivARB(programObj: GLhandleARB, location: GLint, params: *mut GLint);
    /// (gl_static.h:404)
    pub fn glGetShaderSourceARB(obj: GLhandleARB, maxLength: GLsizei, length: *mut GLsizei, source: *mut GLcharARB);
    /// (gl_static.h:405)
    pub fn glTexImage3D(target: GLenum, level: GLint, internalFormat: GLenum, width: GLsizei, height: GLsizei, depth: GLsizei, border: GLint, format: GLenum, r#type: GLenum, pixels: *const GLvoid);
    /// (gl_static.h:406)
    pub fn glTexSubImage3D(target: GLenum, level: GLint, xoffset: GLint, yoffset: GLint, zoffset: GLint, width: GLsizei, height: GLsizei, depth: GLsizei, format: GLenum, r#type: GLenum, pixels: *const GLvoid);
    /// (gl_static.h:407)
    pub fn glCopyTexSubImage3D(target: GLenum, level: GLint, xoffset: GLint, yoffset: GLint, zoffset: GLint, x: GLint, y: GLint, width: GLsizei, height: GLsizei);
    /// (gl_static.h:408)
    pub fn glBlendEquationEXT(a0: GLenum);
    /// (gl_static.h:409)
    pub fn glStencilOpSeparate(a0: GLenum, a1: GLenum, a2: GLenum, a3: GLenum);
    /// (gl_static.h:410)
    pub fn glStencilFuncSeparate(a0: GLenum, a1: GLenum, a2: GLint, a3: GLuint);
    /// (gl_static.h:411)
    pub fn glActiveStencilFaceEXT(a0: GLenum);
    /// (gl_static.h:412)
    pub fn glVertexAttribPointerARB(index: GLuint, size: GLint, r#type: GLenum, normalized: GLboolean, stride: GLsizei, pointer: *const GLvoid);
    /// (gl_static.h:413)
    pub fn glEnableVertexAttribArrayARB(index: GLuint);
    /// (gl_static.h:414)
    pub fn glDisableVertexAttribArrayARB(index: GLuint);
    /// (gl_static.h:415)
    pub fn glBindAttribLocationARB(programObj: GLhandleARB, index: GLuint, name: *const GLcharARB);
    /// (gl_static.h:416)
    pub fn glGetActiveAttribARB(programObj: GLhandleARB, index: GLuint, maxLength: GLsizei, length: *mut GLsizei, size: *mut GLint, r#type: *mut GLenum, name: *mut GLcharARB);
    /// (gl_static.h:417)
    pub fn glGetAttribLocationARB(programObj: GLhandleARB, name: *const GLcharARB) -> GLint;
    /// (gl_static.h:418)
    pub fn glBindBufferARB(target: GLenum, buffer: GLuint);
    /// (gl_static.h:419)
    pub fn glDeleteBuffersARB(n: GLsizei, buffers: *const GLuint);
    /// (gl_static.h:420)
    pub fn glGenBuffersARB(n: GLsizei, buffers: *mut GLuint);
    /// (gl_static.h:421)
    pub fn glIsBufferARB(buffer: GLuint) -> GLboolean;
    /// (gl_static.h:422)
    pub fn glMapBufferARB(target: GLenum, access: GLenum) -> *mut GLvoid;
    /// (gl_static.h:423)
    pub fn glUnmapBufferARB(target: GLenum) -> GLboolean;
    /// (gl_static.h:424)
    pub fn glBufferDataARB(target: GLenum, size: GLsizeiptrARB, data: *const GLvoid, usage: GLenum);
    /// (gl_static.h:425)
    pub fn glBufferSubDataARB(target: GLenum, offset: GLintptrARB, size: GLsizeiptrARB, data: *const GLvoid);
    /// (gl_static.h:426)
    pub fn glGenQueriesARB(n: GLsizei, ids: *mut GLuint);
    /// (gl_static.h:427)
    pub fn glDeleteQueriesARB(n: GLsizei, ids: *const GLuint);
    /// (gl_static.h:428)
    pub fn glIsQueryARB(id: GLuint) -> GLboolean;
    /// (gl_static.h:429)
    pub fn glBeginQueryARB(target: GLenum, id: GLuint);
    /// (gl_static.h:430)
    pub fn glEndQueryARB(target: GLenum);
    /// (gl_static.h:431)
    pub fn glGetQueryivARB(target: GLenum, pname: GLenum, params: *mut GLint);
    /// (gl_static.h:432)
    pub fn glGetQueryObjectivARB(id: GLuint, pname: GLenum, params: *mut GLint);
    /// (gl_static.h:433)
    pub fn glGetQueryObjectuivARB(id: GLuint, pname: GLenum, params: *mut GLuint);
    /// (gl_static.h:434)
    pub fn glSelectTextureSGIS(a0: GLenum);
    /// (gl_static.h:435)
    pub fn glMTexCoord2fSGIS(a0: GLenum, a1: GLfloat, a2: GLfloat);
    /// (gl_static.h:436)
    pub fn glSwapInterval(interval: core::ffi::c_int);
}

// --- Мангл pgl* (gl_static.h:440-869): `#define pglX glX` 1:1 ---
// Алиас того же extern-айтема: вызов pglX(...) == glX(...), отдельный символ не создаётся.
pub use glGetError as pGetError;
pub use glGetString as pGetString;
pub use glAccum as pAccum;
pub use glAlphaFunc as pAlphaFunc;
pub use glArrayElement as pArrayElement;
pub use glBegin as pBegin;
pub use glBindTexture as pBindTexture;
pub use glBitmap as pBitmap;
pub use glBlendFunc as pBlendFunc;
pub use glCallList as pCallList;
pub use glCallLists as pCallLists;
pub use glClear as pClear;
pub use glClearAccum as pClearAccum;
pub use glClearColor as pClearColor;
pub use glClearDepth as pClearDepth;
pub use glClearIndex as pClearIndex;
pub use glClearStencil as pClearStencil;
pub use glIsEnabled as pIsEnabled;
pub use glIsList as pIsList;
pub use glIsTexture as pIsTexture;
pub use glClipPlane as pClipPlane;
pub use glColor3b as pColor3b;
pub use glColor3bv as pColor3bv;
pub use glColor3d as pColor3d;
pub use glColor3dv as pColor3dv;
pub use glColor3f as pColor3f;
pub use glColor3fv as pColor3fv;
pub use glColor3i as pColor3i;
pub use glColor3iv as pColor3iv;
pub use glColor3s as pColor3s;
pub use glColor3sv as pColor3sv;
pub use glColor3ub as pColor3ub;
pub use glColor3ubv as pColor3ubv;
pub use glColor3ui as pColor3ui;
pub use glColor3uiv as pColor3uiv;
pub use glColor3us as pColor3us;
pub use glColor3usv as pColor3usv;
pub use glColor4b as pColor4b;
pub use glColor4bv as pColor4bv;
pub use glColor4d as pColor4d;
pub use glColor4dv as pColor4dv;
pub use glColor4f as pColor4f;
pub use glColor4fv as pColor4fv;
pub use glColor4i as pColor4i;
pub use glColor4iv as pColor4iv;
pub use glColor4s as pColor4s;
pub use glColor4sv as pColor4sv;
pub use glColor4ub as pColor4ub;
pub use glColor4ubv as pColor4ubv;
pub use glColor4ui as pColor4ui;
pub use glColor4uiv as pColor4uiv;
pub use glColor4us as pColor4us;
pub use glColor4usv as pColor4usv;
pub use glColorMask as pColorMask;
pub use glColorMaterial as pColorMaterial;
pub use glColorPointer as pColorPointer;
pub use glCopyPixels as pCopyPixels;
pub use glCopyTexImage1D as pCopyTexImage1D;
pub use glCopyTexImage2D as pCopyTexImage2D;
pub use glCopyTexSubImage1D as pCopyTexSubImage1D;
pub use glCopyTexSubImage2D as pCopyTexSubImage2D;
pub use glCullFace as pCullFace;
pub use glDeleteLists as pDeleteLists;
pub use glDeleteTextures as pDeleteTextures;
pub use glDepthFunc as pDepthFunc;
pub use glDepthMask as pDepthMask;
pub use glDepthRange as pDepthRange;
pub use glDisable as pDisable;
pub use glDisableClientState as pDisableClientState;
pub use glDrawArrays as pDrawArrays;
pub use glDrawBuffer as pDrawBuffer;
pub use glDrawElements as pDrawElements;
pub use glDrawPixels as pDrawPixels;
pub use glEdgeFlag as pEdgeFlag;
pub use glEdgeFlagPointer as pEdgeFlagPointer;
pub use glEdgeFlagv as pEdgeFlagv;
pub use glEnable as pEnable;
pub use glEnableClientState as pEnableClientState;
pub use glEnd as pEnd;
pub use glEndList as pEndList;
pub use glEvalCoord1d as pEvalCoord1d;
pub use glEvalCoord1dv as pEvalCoord1dv;
pub use glEvalCoord1f as pEvalCoord1f;
pub use glEvalCoord1fv as pEvalCoord1fv;
pub use glEvalCoord2d as pEvalCoord2d;
pub use glEvalCoord2dv as pEvalCoord2dv;
pub use glEvalCoord2f as pEvalCoord2f;
pub use glEvalCoord2fv as pEvalCoord2fv;
pub use glEvalMesh1 as pEvalMesh1;
pub use glEvalMesh2 as pEvalMesh2;
pub use glEvalPoint1 as pEvalPoint1;
pub use glEvalPoint2 as pEvalPoint2;
pub use glFeedbackBuffer as pFeedbackBuffer;
pub use glFinish as pFinish;
pub use glFlush as pFlush;
pub use glFogf as pFogf;
pub use glFogfv as pFogfv;
pub use glFogi as pFogi;
pub use glFogiv as pFogiv;
pub use glFrontFace as pFrontFace;
pub use glFrustum as pFrustum;
pub use glGenTextures as pGenTextures;
pub use glGetBooleanv as pGetBooleanv;
pub use glGetClipPlane as pGetClipPlane;
pub use glGetDoublev as pGetDoublev;
pub use glGetFloatv as pGetFloatv;
pub use glGetIntegerv as pGetIntegerv;
pub use glGetLightfv as pGetLightfv;
pub use glGetLightiv as pGetLightiv;
pub use glGetMapdv as pGetMapdv;
pub use glGetMapfv as pGetMapfv;
pub use glGetMapiv as pGetMapiv;
pub use glGetMaterialfv as pGetMaterialfv;
pub use glGetMaterialiv as pGetMaterialiv;
pub use glGetPixelMapfv as pGetPixelMapfv;
pub use glGetPixelMapuiv as pGetPixelMapuiv;
pub use glGetPixelMapusv as pGetPixelMapusv;
pub use glGetPointerv as pGetPointerv;
pub use glGetPolygonStipple as pGetPolygonStipple;
pub use glGetTexEnvfv as pGetTexEnvfv;
pub use glGetTexEnviv as pGetTexEnviv;
pub use glGetTexGendv as pGetTexGendv;
pub use glGetTexGenfv as pGetTexGenfv;
pub use glGetTexGeniv as pGetTexGeniv;
pub use glGetTexImage as pGetTexImage;
pub use glGetTexLevelParameterfv as pGetTexLevelParameterfv;
pub use glGetTexLevelParameteriv as pGetTexLevelParameteriv;
pub use glGetTexParameterfv as pGetTexParameterfv;
pub use glGetTexParameteriv as pGetTexParameteriv;
pub use glHint as pHint;
pub use glIndexMask as pIndexMask;
pub use glIndexPointer as pIndexPointer;
pub use glIndexd as pIndexd;
pub use glIndexdv as pIndexdv;
pub use glIndexf as pIndexf;
pub use glIndexfv as pIndexfv;
pub use glIndexi as pIndexi;
pub use glIndexiv as pIndexiv;
pub use glIndexs as pIndexs;
pub use glIndexsv as pIndexsv;
pub use glIndexub as pIndexub;
pub use glIndexubv as pIndexubv;
pub use glInitNames as pInitNames;
pub use glInterleavedArrays as pInterleavedArrays;
pub use glLightModelf as pLightModelf;
pub use glLightModelfv as pLightModelfv;
pub use glLightModeli as pLightModeli;
pub use glLightModeliv as pLightModeliv;
pub use glLightf as pLightf;
pub use glLightfv as pLightfv;
pub use glLighti as pLighti;
pub use glLightiv as pLightiv;
pub use glLineStipple as pLineStipple;
pub use glLineWidth as pLineWidth;
pub use glListBase as pListBase;
pub use glLoadIdentity as pLoadIdentity;
pub use glLoadMatrixd as pLoadMatrixd;
pub use glLoadMatrixf as pLoadMatrixf;
pub use glLoadName as pLoadName;
pub use glLogicOp as pLogicOp;
pub use glMap1d as pMap1d;
pub use glMap1f as pMap1f;
pub use glMap2d as pMap2d;
pub use glMap2f as pMap2f;
pub use glMapGrid1d as pMapGrid1d;
pub use glMapGrid1f as pMapGrid1f;
pub use glMapGrid2d as pMapGrid2d;
pub use glMapGrid2f as pMapGrid2f;
pub use glMaterialf as pMaterialf;
pub use glMaterialfv as pMaterialfv;
pub use glMateriali as pMateriali;
pub use glMaterialiv as pMaterialiv;
pub use glMatrixMode as pMatrixMode;
pub use glMultMatrixd as pMultMatrixd;
pub use glMultMatrixf as pMultMatrixf;
pub use glNewList as pNewList;
pub use glNormal3b as pNormal3b;
pub use glNormal3bv as pNormal3bv;
pub use glNormal3d as pNormal3d;
pub use glNormal3dv as pNormal3dv;
pub use glNormal3f as pNormal3f;
pub use glNormal3fv as pNormal3fv;
pub use glNormal3i as pNormal3i;
pub use glNormal3iv as pNormal3iv;
pub use glNormal3s as pNormal3s;
pub use glNormal3sv as pNormal3sv;
pub use glNormalPointer as pNormalPointer;
pub use glOrtho as pOrtho;
pub use glPassThrough as pPassThrough;
pub use glPixelMapfv as pPixelMapfv;
pub use glPixelMapuiv as pPixelMapuiv;
pub use glPixelMapusv as pPixelMapusv;
pub use glPixelStoref as pPixelStoref;
pub use glPixelStorei as pPixelStorei;
pub use glPixelTransferf as pPixelTransferf;
pub use glPixelTransferi as pPixelTransferi;
pub use glPixelZoom as pPixelZoom;
pub use glPointSize as pPointSize;
pub use glPolygonMode as pPolygonMode;
pub use glPolygonOffset as pPolygonOffset;
pub use glPolygonStipple as pPolygonStipple;
pub use glPopAttrib as pPopAttrib;
pub use glPopClientAttrib as pPopClientAttrib;
pub use glPopMatrix as pPopMatrix;
pub use glPopName as pPopName;
pub use glPushAttrib as pPushAttrib;
pub use glPushClientAttrib as pPushClientAttrib;
pub use glPushMatrix as pPushMatrix;
pub use glPushName as pPushName;
pub use glRasterPos2d as pRasterPos2d;
pub use glRasterPos2dv as pRasterPos2dv;
pub use glRasterPos2f as pRasterPos2f;
pub use glRasterPos2fv as pRasterPos2fv;
pub use glRasterPos2i as pRasterPos2i;
pub use glRasterPos2iv as pRasterPos2iv;
pub use glRasterPos2s as pRasterPos2s;
pub use glRasterPos2sv as pRasterPos2sv;
pub use glRasterPos3d as pRasterPos3d;
pub use glRasterPos3dv as pRasterPos3dv;
pub use glRasterPos3f as pRasterPos3f;
pub use glRasterPos3fv as pRasterPos3fv;
pub use glRasterPos3i as pRasterPos3i;
pub use glRasterPos3iv as pRasterPos3iv;
pub use glRasterPos3s as pRasterPos3s;
pub use glRasterPos3sv as pRasterPos3sv;
pub use glRasterPos4d as pRasterPos4d;
pub use glRasterPos4dv as pRasterPos4dv;
pub use glRasterPos4f as pRasterPos4f;
pub use glRasterPos4fv as pRasterPos4fv;
pub use glRasterPos4i as pRasterPos4i;
pub use glRasterPos4iv as pRasterPos4iv;
pub use glRasterPos4s as pRasterPos4s;
pub use glRasterPos4sv as pRasterPos4sv;
pub use glReadBuffer as pReadBuffer;
pub use glReadPixels as pReadPixels;
pub use glRectd as pRectd;
pub use glRectdv as pRectdv;
pub use glRectf as pRectf;
pub use glRectfv as pRectfv;
pub use glRecti as pRecti;
pub use glRectiv as pRectiv;
pub use glRects as pRects;
pub use glRectsv as pRectsv;
pub use glRotated as pRotated;
pub use glRotatef as pRotatef;
pub use glScaled as pScaled;
pub use glScalef as pScalef;
pub use glScissor as pScissor;
pub use glSelectBuffer as pSelectBuffer;
pub use glShadeModel as pShadeModel;
pub use glStencilFunc as pStencilFunc;
pub use glStencilMask as pStencilMask;
pub use glStencilOp as pStencilOp;
pub use glTexCoord1d as pTexCoord1d;
pub use glTexCoord1dv as pTexCoord1dv;
pub use glTexCoord1f as pTexCoord1f;
pub use glTexCoord1fv as pTexCoord1fv;
pub use glTexCoord1i as pTexCoord1i;
pub use glTexCoord1iv as pTexCoord1iv;
pub use glTexCoord1s as pTexCoord1s;
pub use glTexCoord1sv as pTexCoord1sv;
pub use glTexCoord2d as pTexCoord2d;
pub use glTexCoord2dv as pTexCoord2dv;
pub use glTexCoord2f as pTexCoord2f;
pub use glTexCoord2fv as pTexCoord2fv;
pub use glTexCoord2i as pTexCoord2i;
pub use glTexCoord2iv as pTexCoord2iv;
pub use glTexCoord2s as pTexCoord2s;
pub use glTexCoord2sv as pTexCoord2sv;
pub use glTexCoord3d as pTexCoord3d;
pub use glTexCoord3dv as pTexCoord3dv;
pub use glTexCoord3f as pTexCoord3f;
pub use glTexCoord3fv as pTexCoord3fv;
pub use glTexCoord3i as pTexCoord3i;
pub use glTexCoord3iv as pTexCoord3iv;
pub use glTexCoord3s as pTexCoord3s;
pub use glTexCoord3sv as pTexCoord3sv;
pub use glTexCoord4d as pTexCoord4d;
pub use glTexCoord4dv as pTexCoord4dv;
pub use glTexCoord4f as pTexCoord4f;
pub use glTexCoord4fv as pTexCoord4fv;
pub use glTexCoord4i as pTexCoord4i;
pub use glTexCoord4iv as pTexCoord4iv;
pub use glTexCoord4s as pTexCoord4s;
pub use glTexCoord4sv as pTexCoord4sv;
pub use glTexCoordPointer as pTexCoordPointer;
pub use glTexEnvf as pTexEnvf;
pub use glTexEnvfv as pTexEnvfv;
pub use glTexEnvi as pTexEnvi;
pub use glTexEnviv as pTexEnviv;
pub use glTexGend as pTexGend;
pub use glTexGendv as pTexGendv;
pub use glTexGenf as pTexGenf;
pub use glTexGenfv as pTexGenfv;
pub use glTexGeni as pTexGeni;
pub use glTexGeniv as pTexGeniv;
pub use glTexImage1D as pTexImage1D;
pub use glTexImage2D as pTexImage2D;
pub use glTexParameterf as pTexParameterf;
pub use glTexParameterfv as pTexParameterfv;
pub use glTexParameteri as pTexParameteri;
pub use glTexParameteriv as pTexParameteriv;
pub use glTexSubImage1D as pTexSubImage1D;
pub use glTexSubImage2D as pTexSubImage2D;
pub use glTranslated as pTranslated;
pub use glTranslatef as pTranslatef;
pub use glVertex2d as pVertex2d;
pub use glVertex2dv as pVertex2dv;
pub use glVertex2f as pVertex2f;
pub use glVertex2fv as pVertex2fv;
pub use glVertex2i as pVertex2i;
pub use glVertex2iv as pVertex2iv;
pub use glVertex2s as pVertex2s;
pub use glVertex2sv as pVertex2sv;
pub use glVertex3d as pVertex3d;
pub use glVertex3dv as pVertex3dv;
pub use glVertex3f as pVertex3f;
pub use glVertex3fv as pVertex3fv;
pub use glVertex3i as pVertex3i;
pub use glVertex3iv as pVertex3iv;
pub use glVertex3s as pVertex3s;
pub use glVertex3sv as pVertex3sv;
pub use glVertex4d as pVertex4d;
pub use glVertex4dv as pVertex4dv;
pub use glVertex4f as pVertex4f;
pub use glVertex4fv as pVertex4fv;
pub use glVertex4i as pVertex4i;
pub use glVertex4iv as pVertex4iv;
pub use glVertex4s as pVertex4s;
pub use glVertex4sv as pVertex4sv;
pub use glVertexPointer as pVertexPointer;
pub use glViewport as pViewport;
pub use glPointParameterfEXT as pPointParameterfEXT;
pub use glPointParameterfvEXT as pPointParameterfvEXT;
pub use glLockArraysEXT as pLockArraysEXT;
pub use glUnlockArraysEXT as pUnlockArraysEXT;
pub use glActiveTextureARB as pActiveTextureARB;
pub use glClientActiveTextureARB as pClientActiveTextureARB;
pub use glGetCompressedTexImage as pGetCompressedTexImage;
pub use glDrawRangeElements as pDrawRangeElements;
pub use glDrawRangeElementsEXT as pDrawRangeElementsEXT;
pub use glMultiTexCoord1f as pMultiTexCoord1f;
pub use glMultiTexCoord2f as pMultiTexCoord2f;
pub use glMultiTexCoord3f as pMultiTexCoord3f;
pub use glMultiTexCoord4f as pMultiTexCoord4f;
pub use glActiveTexture as pActiveTexture;
pub use glClientActiveTexture as pClientActiveTexture;
pub use glCompressedTexImage3DARB as pCompressedTexImage3DARB;
pub use glCompressedTexImage2DARB as pCompressedTexImage2DARB;
pub use glCompressedTexImage1DARB as pCompressedTexImage1DARB;
pub use glCompressedTexSubImage3DARB as pCompressedTexSubImage3DARB;
pub use glCompressedTexSubImage2DARB as pCompressedTexSubImage2DARB;
pub use glCompressedTexSubImage1DARB as pCompressedTexSubImage1DARB;
pub use glDeleteObjectARB as pDeleteObjectARB;
pub use glGetHandleARB as pGetHandleARB;
pub use glDetachObjectARB as pDetachObjectARB;
pub use glCreateShaderObjectARB as pCreateShaderObjectARB;
pub use glShaderSourceARB as pShaderSourceARB;
pub use glCompileShaderARB as pCompileShaderARB;
pub use glCreateProgramObjectARB as pCreateProgramObjectARB;
pub use glAttachObjectARB as pAttachObjectARB;
pub use glLinkProgramARB as pLinkProgramARB;
pub use glUseProgramObjectARB as pUseProgramObjectARB;
pub use glValidateProgramARB as pValidateProgramARB;
pub use glBindProgramARB as pBindProgramARB;
pub use glDeleteProgramsARB as pDeleteProgramsARB;
pub use glGenProgramsARB as pGenProgramsARB;
pub use glProgramStringARB as pProgramStringARB;
pub use glProgramEnvParameter4fARB as pProgramEnvParameter4fARB;
pub use glProgramLocalParameter4fARB as pProgramLocalParameter4fARB;
pub use glUniform1fARB as pUniform1fARB;
pub use glUniform2fARB as pUniform2fARB;
pub use glUniform3fARB as pUniform3fARB;
pub use glUniform4fARB as pUniform4fARB;
pub use glUniform1iARB as pUniform1iARB;
pub use glUniform2iARB as pUniform2iARB;
pub use glUniform3iARB as pUniform3iARB;
pub use glUniform4iARB as pUniform4iARB;
pub use glUniform1fvARB as pUniform1fvARB;
pub use glUniform2fvARB as pUniform2fvARB;
pub use glUniform3fvARB as pUniform3fvARB;
pub use glUniform4fvARB as pUniform4fvARB;
pub use glUniform1ivARB as pUniform1ivARB;
pub use glUniform2ivARB as pUniform2ivARB;
pub use glUniform3ivARB as pUniform3ivARB;
pub use glUniform4ivARB as pUniform4ivARB;
pub use glUniformMatrix2fvARB as pUniformMatrix2fvARB;
pub use glUniformMatrix3fvARB as pUniformMatrix3fvARB;
pub use glUniformMatrix4fvARB as pUniformMatrix4fvARB;
pub use glGetObjectParameterfvARB as pGetObjectParameterfvARB;
pub use glGetObjectParameterivARB as pGetObjectParameterivARB;
pub use glGetInfoLogARB as pGetInfoLogARB;
pub use glGetAttachedObjectsARB as pGetAttachedObjectsARB;
pub use glGetUniformLocationARB as pGetUniformLocationARB;
pub use glGetActiveUniformARB as pGetActiveUniformARB;
pub use glGetUniformfvARB as pGetUniformfvARB;
pub use glGetUniformivARB as pGetUniformivARB;
pub use glGetShaderSourceARB as pGetShaderSourceARB;
pub use glTexImage3D as pTexImage3D;
pub use glTexSubImage3D as pTexSubImage3D;
pub use glCopyTexSubImage3D as pCopyTexSubImage3D;
pub use glBlendEquationEXT as pBlendEquationEXT;
pub use glStencilOpSeparate as pStencilOpSeparate;
pub use glStencilFuncSeparate as pStencilFuncSeparate;
pub use glActiveStencilFaceEXT as pActiveStencilFaceEXT;
pub use glVertexAttribPointerARB as pVertexAttribPointerARB;
pub use glEnableVertexAttribArrayARB as pEnableVertexAttribArrayARB;
pub use glDisableVertexAttribArrayARB as pDisableVertexAttribArrayARB;
pub use glBindAttribLocationARB as pBindAttribLocationARB;
pub use glGetActiveAttribARB as pGetActiveAttribARB;
pub use glGetAttribLocationARB as pGetAttribLocationARB;
pub use glBindBufferARB as pBindBufferARB;
pub use glDeleteBuffersARB as pDeleteBuffersARB;
pub use glGenBuffersARB as pGenBuffersARB;
pub use glIsBufferARB as pIsBufferARB;
pub use glMapBufferARB as pMapBufferARB;
pub use glUnmapBufferARB as pUnmapBufferARB;
pub use glBufferDataARB as pBufferDataARB;
pub use glBufferSubDataARB as pBufferSubDataARB;
pub use glGenQueriesARB as pGenQueriesARB;
pub use glDeleteQueriesARB as pDeleteQueriesARB;
pub use glIsQueryARB as pIsQueryARB;
pub use glBeginQueryARB as pBeginQueryARB;
pub use glEndQueryARB as pEndQueryARB;
pub use glGetQueryivARB as pGetQueryivARB;
pub use glGetQueryObjectivARB as pGetQueryObjectivARB;
pub use glGetQueryObjectuivARB as pGetQueryObjectuivARB;
pub use glSelectTextureSGIS as pSelectTextureSGIS;
pub use glMTexCoord2fSGIS as pMTexCoord2fSGIS;
pub use glSwapInterval as pSwapInterval;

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
        assert_eq!(size_of::<GLsizei>(), 4);
        // Как в gl_export.h (`typedef int ...ARB`), не ptr-sized.
        assert_eq!(size_of::<GLintptrARB>(), 4);
        assert_eq!(size_of::<GLsizeiptrARB>(), 4);
    }
    #[test]
    fn gl_pointer_shapes() {
        // Только типы-указатели: сами extern-fn в тестах не вызываются/не адресуются,
        // иначе тест-бинарь потребовал бы линковки с libGL.
        assert_eq!(size_of::<*const GLubyte>(), size_of::<usize>());
        assert_eq!(size_of::<*mut *mut GLvoid>(), size_of::<usize>());
        assert_eq!(size_of::<*const *const GLcharARB>(), size_of::<usize>());
    }
}
