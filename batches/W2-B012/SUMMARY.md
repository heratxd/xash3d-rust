# W2-B012 — `xash3d/engine/vgui_api.h` → Rust (standalone `w2_b012`)

## API
- **Структуры (`#[repr(C)]`)**:
  - `vpoint_t` — 2 поля (`point: vec2_t`, `coord: vec2_t`), size 16, offsets 0/8.
  - `vguiapi_t` (alias `vguiapi_s = vguiapi_t`) — поле `initialized: qboolean` +
    **27 function-pointer полей** в исходном порядке C (`DrawInit` … `MouseMove`).
- **Enum'ы (`#[repr(C)]`, размер 4 байта = C `int`, значения и C-имена вариантов сохранены)**:
  - `VGUI_MouseCode` — 4 варианта (`MOUSE_LEFT=0` … `MOUSE_LAST=3`);
  - `VGUI_KeyCode` — 104 варианта (`KEY_0=0` … `KEY_LAST=103`; ключевые точки сверены в тестах:
    `KEY_A=10`, `KEY_Z=35`, `KEY_PAD_0=36`, `KEY_SPACE=64`, `KEY_ESCAPE=69`, `KEY_F1=91`, `KEY_F12=102`);
  - `VGUI_KeyAction` — 3 (`KA_TYPED=0`, `KA_PRESSED`, `KA_RELEASED`);
  - `VGUI_MouseAction` — 4 (`MA_PRESSED=0` … `MA_WHEEL`);
  - `VGUI_DefaultCursor` — 15 (`dc_user=0` … `dc_last=14`).
  - Итого enum-вариантов: 130. У каждого enum есть `#[default]` (первый вариант) и derived `Debug/Clone/Copy/PartialEq/Eq/Hash`.
- **Колбэки**: каждый fn-pointer → `Option<unsafe extern "C" fn(...)>` (nullable в C);
  SAFETY-требования к вызывающему — в doc-комментарии модуля.
  Маппинг: `int→c_int`, `int*→*mut c_int`, `const char*→*const c_char`,
  `const byte*→*const byte`, `const vpoint_t*→*const vpoint_t`,
  `size_t→usize` (`EngineMalloc`), `void*→*mut c_void` (`EngineMalloc`, `GetPanel`).
- **Dep-типы (локальные, помечены `integrator: dedup`)**: `byte=u8`, `vec_t=f32`,
  `vec2_t=[f32; 2]`, `qboolean` — `#[repr(C)]` enum `{False=0, True=1}` (4 байта, как C-enum/int)
  + константы `FALSE`/`TRUE`.
- Итого публичных items: **14** (5 enum из заголовка + `qboolean`, 2 struct, 1 alias `vguiapi_s`,
  3 type alias dep-типов, 2 const `FALSE`/`TRUE`); полей `vguiapi_t`: 28.

## Placeholders
- Opaque-заглушек нет: все dep-типы используются по значению/за указателями и определены локально полностью.
- `void*` из C (`EngineMalloc`, `GetPanel`) → `*mut c_void` (не opaque struct, а стандартный C-указатель);
  конкретного типа панели в заголовке нет.
- `PartialEq` для `vguiapi_t` не выведен (сравнение fn-указателей бессмысленно).

## Tests
- `cargo test`: **8 passed, 0 failed** (0 unit, 8 integration в `tests/api.rs`, 0 doc).
- Проверено: значения всех 5 enum'ов (включая границы `KEY_LAST=103`, `dc_last=14`),
  dep-типы и `qboolean` (size 4), layout `vpoint_t` (16 байт, offsets 0/8),
  `Default` (`initialized=False`, все 27 колбэков `None`),
  layout 64-bit (`vguiapi_t` size=224, `initialized`=0, `DrawInit`=8, `MouseMove`=216)
  и 32-bit ветка (size=112), назначение+вызов колбэков (`Startup`, `Key`, `Mouse`, `GetColor`, `GenerateTexture`, `IsInGame`, `ProcessUtfChar`).
- Имена enum-вариантов и полей/колбэков сверены скриптом против исходного заголовка (полное совпадение порядка).
- C-layout сверен `cc -std=gnu17` против оригинального заголовка: `vguiapi_t` size=224/align=8,
  `DrawInit`=8/`Mouse`=200/`Key`=208/`MouseMove`=216, `vpoint_t`=16 — совпадает с Rust.

## NEEDS (integrator)
- Dedup локальных dep-типов `byte`/`vec_t`/`vec2_t`/`qboolean` (+ `FALSE`/`TRUE`) с владельцем
  `xash3d_types.h` / основным крейтом; внимание: в части батчей `qboolean` определён как `bool` (1 байт) —
  здесь выбран ABI-точный `#[repr(C)]` enum (4 байта), расхождение нужно унифицировать.
- Решить тип возвращаемого `GetPanel()` (`*mut c_void`) при появлении конкретного типа панели.
- Вызывающие места обязаны следовать SAFETY из модуля: проверка `Some`, валидные указатели на время вызова;
  память от `EngineMalloc` освобождает C-сторона (free в заголовке нет).
