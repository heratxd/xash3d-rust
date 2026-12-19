# W3-B008 — gl_dynamic.h

Источник: `xash3d/engine/client/gl_dynamic.h` (446 строк)
Крейт: `w3_b008`, edition 2021, ZERO deps, `src/lib.rs`

## Важно: расхождение с заданием

В задании сказано «dynamic lights types/consts, repr(C) structs incl. dlight arrays»,
но фактический файл `gl_dynamic.h` — это **не** dynamic lights. Это динамически
загружаемые указатели на функции OpenGL. Структур, констант и тел функций в файле нет
(проверено полным чтением). Портировано ровно то, что есть в файле.

## API (что в src/lib.rs)

- Dedup-локальные GL-типы (section `// --- dedup: локальные GL-типы ... ---`):
  `GLenum=u32`, `GLfloat=f32`, `GLdouble=f64`, `GLvoid=c_void`, `GLboolean=u8`,
  `GLbyte=i8`, `GLubyte=u8`, `GLshort=i16`, `GLushort=u16`, `GLint=c_int`,
  `GLuint=u32`, `GLsizei=i32`, `GLclampf=f32`, `GLclampd=f64`, `GLbitfield=u32`,
  `GLcharARB=c_char`, `GLhandleARB=u32`, `GLsizeiptrARB=isize`, `GLintptrARB=isize` — 19 шт.
- `pub type pglDebugProcARB = extern "system" fn(...)` — единственный typedef (строка 438),
  используется в `pglDebugMessageCallbackARB`.
- 434 `pub static mut pgl*` в `extern "C"`: `Option<extern "system" fn(ARGS) -> RET>`
  ровно по сигнатурам заголовка (`APIENTRY` → `extern "system"`, void-возврат опущен).
  Имена аргументов сохранены где есть в C; безымянные → `a0, a1, ...`;
  ключевые слова Rust → raw identifiers (`r#type`, `r#ref`).
- 1 исключение: `pglGetProcAddress` в C объявлена обычной функцией (не указателем) —
  портирована как `pub fn pglGetProcAddress(*const GLubyte) -> *mut c_void` в том же extern-блоке.
- Указатели: `const T*` → `*const T`, `T*` → `*mut T`, `GLvoid* *params` → `*mut *mut GLvoid`,
  `const GLcharARB**` → `*const *const GLcharARB` (для `**` const распространён на оба уровня — приближение).
- Тесты: размеры GL-скаляров и то, что `pglDebugProcARB` — fn-указатель. Сами extern-статики в тестах не трогаются (линковка без определений из gl_dynamic.c).

## NEEDS (что нужно извне / не в этом файле)

- Определения самих символов `pgl*` и логика загрузки (GlLoadExtensions / gl_dynamic.c и т.п.) — вне заголовка; здесь только декларации, как в C.
- Канонические GL-типы из gl.h/glext.h при дедупликации заменить локальные алиасы (помечены `dedup`).
- Если нужен именно dlight — это другой файл (реф. движка `cl_studio`/рендер), в `gl_dynamic.h` его нет.
