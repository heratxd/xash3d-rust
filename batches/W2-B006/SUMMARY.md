# W2-B006 — `xash3d/engine/mobility_int.h` → Rust (crate `w2_b006`)

## Файлы
- `Cargo.toml` — package `w2_b006`, edition 2021, ноль зависимостей.
- `src/lib.rs` — порт модуля.
- `tests/api.rs` — интеграционные тесты (5 шт.).
- `SUMMARY.md` — этот файл.

## API

| Группа | Что портировано |
|---|---|
| Константы (13) | `MOBILITY_API_VERSION: c_int = 2`; `MOBILITY_CLIENT_EXPORT: &str = "HUD_MobilityInterface"`; `VIBRATE_NORMAL: u32 = 1<<0`; `TOUCH_FL_*` ×10 (`HIDE`, `NOEDIT`, `CLIENT`, `MP`, `SP`, `DEF_SHOW`, `DEF_HIDE`, `DRAW_ADDITIVE`, `STROKE`, `PRECISION` = `1u32<<0..9`) |
| Структура (1 + алиас) | `#[repr(C)] mobile_engfuncs_t` (13 полей: `version: c_int` + 12 fn-указателей), алиас `mobile_engfuncs_s` |
| Typedef (1) | `pfnMobilityInterface = unsafe extern "C" fn(*mut mobile_engfuncs_t) -> c_int` |

Поля-функции — `Option<unsafe extern "C" fn(..)>` (`None` == C `NULL`,
размер не меняется). Маппинг типов: `int`→`c_int`, `float`→`f32`,
`char`→`c_char`, `unsigned char`→`c_uchar`, `const char*`→`*const c_char`,
`unsigned char*`→`*mut c_uchar`, `void*`→`*mut c_void`;
`pfnSys_Warn` — variadic `unsafe extern "C" fn(*const c_char, ...)`.

Layout сверен с gcc (`-std=c11`, x86_64, оригинал как есть):
`mobile_engfuncs_t` = 104 байта, align 8; `version` @ 0, fn-поля @ 8..104
шагом 8 — всё проверено тестами через `offset_of!`.

## Тесты
`cargo test`: **5 passed, 0 failed** (0 unit, 5 интеграционных, 0 doc).
Покрыты: значения всех 13 констант, offsets/размер структуры, `Default`
(все поля `None`, `version == 0`), вызовы через `Some`-указатели
(`pfnVibrate`, `pfnDrawScaledCharacter`, `pfnGetNativeObject`,
`pfnMobilityInterface` включая NULL-ветку), сигнатуры кнопочных функций.

Примечание: вызов `pfnSys_Warn` в тестах не выполняется — определение
variadic-fn на stable Rust недоступно (`c_variadic` unstable); сигнатура
поля проверяется на уровне типа (объявление variadic FFI-типа стабильно).

## NEEDS
none — внешних типов-зависимостей нет (только `std::os::raw`), локальных
dedup-типов не требуется.
