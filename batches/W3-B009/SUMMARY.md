# W3-B009 — gl_export.h → Rust (PASS 1)

Источник: `xash3d/engine/client/gl_export.h` (781 строка, Uncle Mike, GPL-3.0-or-later).
Крейт: `w3_b009`, edition 2021, ZERO deps, `src/lib.rs`.

## Что в файле на самом деле

Только два блока: GL typedefs (строки 23–42) и числовые `#define` (45–773).
**Нет**: структур, enum, function-pointer typedefs, callback-таблиц, `repr(C)`-типов.
Строки 775–779 подключают `gl_static.h` / `gl_dynamic.h` — вся fn-таблица
`ref_gl` (прототипы gl* и указатели) живёт там, в этот файл не входит.

## API counts

| Сущность | C | Rust |
|---|---|---|
| GL typedefs | 20 (вкл. `GLmatrix[16]`) | 20 type aliases |
| DEDUP(platform) базовых типов | 3 (`byte`/`word`/`uint`, не в этом файле) | 3 (`Byte`/`Word`/`Uint`) |
| Value `#define` (hex/dec) | 666 | 641 `pub const` (unique) |
| Дублирующиеся имена | 23 имени, 25 лишних вхождений | по 1 объявлению, помечены `// C: xN` |
| Non-value `#define` | 2 (`GL_EXPORT_H`, `APIENTRY`) | 0 (не портируются, см. ниже) |
| Структуры / fn-подписи / callback typedefs | 0 | 0 |

Дубли (проверено скриптом: у всех дублей значение идентично первому):
`GL_DEPTH_TEST` x2, `GL_TEXTURE_WRAP_R` x2, `GL_MAX_TEXTURE_UNITS_ARB` x2,
`GL_FLOAT_VEC2/3/4_ARB` x2, `GL_FLOAT_MAT2/3/4_ARB` x2,
`GL_MAX_VERTEX_ATTRIBS_ARB` x2, `GL_MAX_TEXTURE_IMAGE_UNITS_ARB` x3,
`GL_MAX_TEXTURE_COORDS_ARB` x3, `GL_VERTEX_PROGRAM_POINT_SIZE_ARB` x2,
`GL_VERTEX_PROGRAM_TWO_SIDE_ARB` x2, `GL_VERTEX_ATTRIB_ARRAY_ENABLED_ARB` x2,
`GL_VERTEX_ATTRIB_ARRAY_SIZE_ARB` x2, `GL_VERTEX_ATTRIB_ARRAY_STRIDE_ARB` x2,
`GL_VERTEX_ATTRIB_ARRAY_TYPE_ARB` x2, `GL_VERTEX_ATTRIB_ARRAY_NORMALIZED_ARB` x2,
`GL_CURRENT_VERTEX_ATTRIB_ARB` x2, `GL_VERTEX_ATTRIB_ARRAY_POINTER_ARB` x2,
`GL_DOT3_RGB_ARB` x2, `GL_DOT3_RGBA_ARB` x2.

## Маппинг типов (1:1)

- `GLenum`/`GLbitfield`/`GLuint`/`GLhandleARB`: `uint` → `Uint` (`u32`)
- `GLboolean`/`GLubyte`: `byte` → `Byte` (`u8`)
- `GLushort`: `word` → `Word` (`u16`)
- `GLbyte`: `i8`, `GLshort`: `i16`, `GLint`/`GLsizei`: `i32`
- `GLfloat`/`GLclampf`: `f32`, `GLdouble`/`GLclampd`: `f64`
- `GLvoid`: `c_void`; `GLcharARB`: `c_char` (платформенный `char`)
- `GLmatrix`: `[GLfloat; 16]`
- Все константы: `pub const NAME: GLenum = 0x…` (C-макросы нетипизированы;
  типизация `GLenum` — как в Khronos glext, включая `GL_TRUE`/`GL_FALSE`, `WGL_*`, `ERROR_*`)

## Placeholders / пропущено

- `APIENTRY` (пустой макрос, строки 19–21): в Rust не нужен — отмечено комментарием в конце `lib.rs`.
- Guard `GL_EXPORT_H`: не портируется.

## NEEDS (на центральную сборку / следующие батчи)

1. **fn-таблица `ref_gl` отсутствует в файле.** Нужно отдельным батчем портировать
   `gl_dynamic.h` (и при необходимости `gl_static.h`): там прототипы gl* и
   указатели вида `extern "C" fn` / `Option<unsafe extern "C" fn>` + SAFETY-док.
   В этом батче callback/fn-pointer typedefs выдумывать не стали.
2. **DEDUP(platform):** `Byte`/`Word`/`Uint` — локальные копии
   (`u8` из `common/xash3d_types.h:4`, `u16` из `common/const.h:745`,
   `u32` из `engine/common/common.h:133`). При дедупликации заменить на
   канонические платформенные типы.
3. **`GLintptrARB`/`GLsizeiptrARB` = `int` в C** (не `intptr_t`/`isize`, как в Khronos):
   сохранено 1:1 как `i32`. Если центральная сборка решит выравнивать под Khronos —
   менять осознанно, это меняет ABI против оригинального заголовка.
4. Дубли `#define` в C (23 имени, значения совпадают): при дедупликации не потерять,
   экспортируется по одному имени.
