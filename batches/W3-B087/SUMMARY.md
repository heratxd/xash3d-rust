# W3-B087 — порт `xash3d/loader/glvars.h`

Исходник: `/home/heratxd/dev/xash3drust/xash3d/loader/glvars.h` (1126 строк).
Крейт: `w3_b087`, edition 2021, ноль зависимостей, один `src/lib.rs`.

## Что внутри

| Категория | Количество |
|---|---|
| typedef (GL-типы) | 20 |
| `#define GL_*` константы (уникальные) | 599 |
| дубли `#define` в исходнике (схлопнуты) | 24 вхождений / 22 имён |
| `extern` fn-указатели `ldrpgl*` | 470 |
| прочие объявления | 1 (`expwglGetProcAddress`) |

- Типы: `GLenum=u32`, `GLboolean=u8`, `GLbitfield=u32`, `GLvoid=c_void` (нужен только
  под указателями; в C это `void`), `GLbyte=i8`, `GLshort=i16`, `GLint=i32`,
  `GLubyte=u8`, `GLushort=u16`, `GLuint=u32`, `GLsizei=i32`, `GLfloat/GLclampf=f32`,
  `GLdouble/GLclampd=f64`, `GLintptrARB=i32`, `GLsizeiptrARB=i32` (в исходнике —
  `int`, не `isize`! сохранено точно), `GLcharARB/GLchar=c_char`, `GLhandleARB=u32`.
- Константы: все как `pub const NAME: GLenum = <значение>;`, порядок как в исходнике.
  Дубли (одинаковые имя+значение, конфликтов значений нет) оставлены один раз:
  GL_CURRENT_VERTEX_ATTRIB_ARB, GL_DEPTH_TEST, GL_FLOAT_MAT2_ARB, GL_FLOAT_MAT3_ARB, GL_FLOAT_MAT4_ARB, GL_FLOAT_VEC2_ARB, GL_FLOAT_VEC3_ARB, GL_FLOAT_VEC4_ARB, GL_MAX_TEXTURE_COORDS_ARB, GL_MAX_TEXTURE_IMAGE_UNITS_ARB, GL_MAX_TEXTURE_UNITS_ARB, GL_MAX_VERTEX_ATTRIBS_ARB, GL_TEXTURE2_ARB, GL_TEXTURE_WRAP_R, GL_VERTEX_ATTRIB_ARRAY_ENABLED_ARB, GL_VERTEX_ATTRIB_ARRAY_NORMALIZED_ARB, GL_VERTEX_ATTRIB_ARRAY_POINTER_ARB, GL_VERTEX_ATTRIB_ARRAY_SIZE_ARB, GL_VERTEX_ATTRIB_ARRAY_STRIDE_ARB, GL_VERTEX_ATTRIB_ARRAY_TYPE_ARB, GL_VERTEX_PROGRAM_POINT_SIZE_ARB, GL_VERTEX_PROGRAM_TWO_SIDE_ARB.
- Функции: каждый `extern ret (*ldrpglX)(args);` →
  `pub static mut ldrpglX: Option<extern "C" fn(args) -> ret> = None;`
  Имена/регистр/сигнатуры точно как в C (включая странности исходника, напр.
  `ldrpglDebugMessageCallbackARB(GLvoid*, GLvoid*)`, `ldrpglLockArraysEXT(int,int)` —
  `int` → `c_int`, безымянные параметры остались безымянными). Маппинг указателей:
  `const T*` → `*const T`, `T*` → `*mut T`, `const T**` → `*const *const T`, `void*` → `*mut c_void`.
- `expwglGetProcAddress`: объявлена как `extern "system" fn` + алиас типа
  `ExpWglGetProcAddress`. В C это `static` функция (`STDCALL` игнорируется на Linux x86_64).

## SAFETY

На каждый `ldrpgl*` при вызове: загрузка через loader → проверка `is_some()` →
вызов только при живом GL-контексте на текущем потоке. Запись/чтение статиков
`unsafe` (гонки потоков = UB, как в C). Полная нота — в док-комментарии `src/lib.rs`.

## NEEDS (на центральную сборку / слияние)

- **DEDUP (типы):** все 20 GL-алиасов помечены `LOCAL / dedup` — при слиянии с другими
  батчами (прочие GL/OpenGL заголовки) свести к одному каноническому модулю типов,
  иначе возможны конфликты/дублирующиеся определения на уровне workspace.
- **DEDUP (константы):** 599 `GL_*` почти наверняка пересекаются с константами других
  GL-заголовков; при слиянии дедуплицировать по имени (здесь дубли внутри файла уже схлопнуты).
- `expwglGetProcAddress` — внешнее объявление без определения в этом крейте: линковаться
  будет только если потребитель не тянет символ / даст свою реализацию. Проверить при
  центральной сборке; при необходимости заменить на тип указателя без extern-блока.
- `GLintptrARB`/`GLsizeiptrARB` оставлены `i32` как в исходнике (нативных `isize` там нет) —
  при слиянии с современным GL определиться, не менять ли на `isize` централизованно.
- `ldrpgl*` — `static mut Option<…>`; если в будущем нужен потокобезопасный реестр,
  потребителю придётся оборачивать самому (в этом батче поведение C сохранено 1-в-1).
