# W1-B018 — ivoicetweak.h

Источник: `xash3d/common/ivoicetweak.h` (40 строк).

## API (src/lib.rs)

| C | Rust |
|---|---|
| `enum VoiceTweakControl { MicrophoneVolume=0, OtherSpeakerScale=1 }` | `#[repr(i32)] enum VoiceTweakControl` (те же варианты/значения), `ALL`, `as_i32()`, `From<i32>`/`TryFrom<i32>` (Err для вне `0..=1`), `Default = MicrophoneVolume` |
| `struct IVoiceTweak_s { int(*)(void); void(*)(void); void(*)(VoiceTweakControl,float); float(*)(VoiceTweakControl); int(*)(void); }` | `#[repr(C)] struct IVoiceTweak` с полями в том же порядке: `StartVoiceTweakMode`, `EndVoiceTweakMode`, `SetControlFloat`, `GetControlFloat`, `GetSpeakingVolume` |

Function-pointer типы — именованные алиасы `*Fn`
(`StartVoiceTweakModeFn`, `EndVoiceTweakModeFn`, `SetControlFloatFn`,
`GetControlFloatFn`, `GetSpeakingVolumeFn`); поля — `Option<...Fn>`
(`None` ≡ NULL в C). `int` → `std::ffi::c_int`, `float` → `f32`.
`IVoiceTweak::EMPTY` — полностью пустая таблица (zeroed C struct).
SAFETY по контрактам (0 = ошибка у `StartVoiceTweakMode`, значения
`0.0..=1.0`, только определённые варианты enum) — в doc-комментарии крейта.

Крейт: `w1_b018`, edition 2021, zero deps. Тесты: `tests/ivoicetweak.rs`
(enum-значения/TryFrom, layout/порядок полей, roundtrip через mock-таблицу).

## NEEDS
none — внешних типов нет, dedup не требуется.
