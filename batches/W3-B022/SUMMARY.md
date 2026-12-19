# W3-B022 — gl_static.h

Источник: `xash3d/engine/client/gl_static.h` (872 строки)
Крейт: `w3_b022`, edition 2021, ZERO deps, `src/lib.rs` (1368 строк)

## Важно: расхождение с заданием

В задании сказано «static GL state structs/consts, repr(C) где struct;
static inline data/globals». Фактически в файле **нет** ни структур, ни
констант, ни typedef-ов, ни тел функций, ни static inline данных/глобалов
(проверено полным чтением). Это вторая ветка подключения из
`gl_export.h:775-776` (`#ifdef XASH_GL_STATIC` → `gl_static.h`, иначе
`gl_dynamic.h`): только прототипы и макрос-мангл. Портировано ровно то,
что есть.

## API counts

| Сущность | C | Rust |
|---|---|---|
| Прототипы функций `gl*` (строки 5–436) | 430 | 430 `pub fn` в `extern "C"` |
| Макросы `#define pglX glX` (строки 440–869) | 430 | 430 `pub use glX as pglX;` (алиасы тех же айтемов, 1:1 по порядку) |
| Структуры / константы / typedef-ы / тела | 0 | 0 |
| Dedup GL-типов (не в этом файле, из `gl_export.h:23-41`) | 19 используемых | 19 type aliases |

- Сигнатуры сохранены 1:1: имена аргументов где есть в C; безымянные
  (напр. `glActiveTextureARB(GLenum)`, `glLockArraysEXT(int,int)`) →
  `a0, a1, ...`; ключевые слова Rust → raw identifiers (`r#type`, `r#ref`).
- Указатели: `const T*` → `*const T`, `T*` → `*mut T`,
  `GLvoid* *params` → `*mut *mut GLvoid`,
  `const GLcharARB**` → `*const *const GLcharARB` (как в W3-B008).
  Голое `void*`/`const void*` (строки 354–359) → `GLvoid` (= `c_void`).
- Возвраты: `void` опущен; `GLenum` (`glGetError`), `*const GLubyte`
  (`glGetString`), `GLboolean` (Is*/Unmap*), `GLint` (Get*Location*ARB),
  `GLhandleARB` (GetHandle/Create*ARB), `*mut GLvoid` (`glMapBufferARB`).
- Голый C `int` (`glLockArraysEXT`, `glSwapInterval`) → `core::ffi::c_int`.
- Тесты: только размеры скаляров и шейпы указателей; сами extern-fn в
  тестах не адресуются (иначе тест-бинарь потребовал бы линковки с libGL).

## Dedup-типы (локальные копии, канон — gl_export.h:23-41)

`GLenum=u32`, `GLboolean=u8`, `GLbitfield=u32`, `GLvoid=c_void`, `GLbyte=i8`,
`GLshort=i16`, `GLint=c_int`, `GLubyte=u8`, `GLushort=u16`, `GLuint=u32`,
`GLsizei=i32`, `GLfloat=f32`, `GLclampf=f32`, `GLdouble=f64`, `GLclampd=f64`,
`GLintptrARB=i32`, `GLsizeiptrARB=i32`, `GLcharARB=c_char`, `GLhandleARB=u32`.

Внимание: `GLintptrARB`/`GLsizeiptrARB` в gl_export.h — `int` (не
`intptr_t`), поэтому `i32` 1:1 (как W3-B009). В W3-B008 они `isize` —
при центральной дедупликации выбрать одно значение.

## NEEDS

1. **Символы `gl*`**: заголовок только декларирует; прямая линковка с
   libGL (`-lGL`) — на стороне собираемого бинаря/центральной сборки.
   Определений в C в этом файле нет и здесь не выдумывались.
2. **DEDUP-типы**: заменить локальные алиасы каноническими из
   `gl_export.h` (батч W3-B009) при дедупликации; заодно решить
   `GLintptrARB`/`GLsizeiptrARB`: `i32` (gl_export.h, этот батч) vs
   `isize` (W3-B008).
3. **`APIENTRY`**: в gl_static.h отсутствует (в gl_export.h определён
   пустым/`__stdcall` по платформе); здесь plain `extern "C"`, как все
   прямые прототипы libGL на Linux. Если понадобится Windows-stdcall
   ветка — отдельное решение при интеграции (см. W3-B008: `extern "system"`).
4. **Взаимная исключительность веток**: `gl_static.h` и `gl_dynamic.h`
   (W3-B008) подключаются альтернативно; их `pgl*` в Rust имеют разную
   природу (статические alias-fn vs `static mut Option<fn>` указатели) —
   при слиянии в один крейт нужен feature/выбор одной ветки, оба в одном
   модуле не уживутся.
