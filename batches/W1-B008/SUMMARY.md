# W1-B008 — `xash3d/common/demo_api.h` → Rust (standalone crate `w1_b008`)

## Файлы
- `Cargo.toml` — package `w1_b008`, edition 2021, zero dependencies.
- `src/lib.rs` — порт + unit-тесты (`#[cfg(test)]`).
- `tests/api.rs` — интеграционный тест публичного API.
- `SUMMARY.md` — этот файл.

## API (точно по C, 27 строк)
- **1 `pub struct`**: `demo_api_s` (`#[repr(C)]`, порядок полей как в C):
  - `IsRecording: Option<unsafe extern "C" fn() -> i32>`
  - `IsPlayingback: Option<unsafe extern "C" fn() -> i32>` — написание сохранено как в C (sic, не `IsPlayback`)
  - `IsTimeDemo: Option<unsafe extern "C" fn() -> i32>`
  - `WriteBuffer: Option<unsafe extern "C" fn(i32, *mut u8)>` — C: `void (*)(int size, unsigned char *buffer)`
- **1 `pub type` алиас**: `demo_api_t = demo_api_s`.
- Констант, enum, свободных функций и макросов в исходнике нет; include guard `DEMO_API_H` не портируется. `int` → `i32`, `unsigned char*` → `*mut u8` (non-const, как в C).
- Derive: `Debug, Clone, Copy, Default` (`Default` = все поля `None` ≡ C `NULL`). `PartialEq/Eq` специально не выведены: сравнение адресов fn-указателей бессмысленно и даёт `unpredictable_function_pointer_comparisons` ворнинги.

## Placeholders
- **Нет**: opaque-заглушек и внешних типов файл не требует (только примитивы C). Все 4 поля — настоящие `Option<unsafe extern "C" fn(..)>`, заглушечных тел нет.

## SAFETY
- Вызывающий обязан проверить `Some(..)` перед вызовом (C: null-check); `None` ≡ `NULL`.
- Для `WriteBuffer`: при `size > 0` вызывающий гарантирует валидный (не-null, читаемый/записываемый) диапазон из `size` байт; контракт при `size <= 0` задаёт C-реализация.

## Тесты
`cargo test` в `batches/W1-B008/`: **5 passed, 0 failed** (4 unit в `lib.rs` + 1 интеграционный в `tests/api.rs`, 0 doc-tests), без ворнингов. Проверено: default=`None`×4, offsets 0/8/16/24 и size 32 на 64-bit (4 указателя), алиас `demo_api_t` ≡ `demo_api_s`, реальные вызовы через `Some`-указатели (возвраты 1/0/-1, `WriteBuffer` суммирует и перезаписывает буфер).

## NEEDS (для интегратора)
- Зависимостей нет — dedup не требуется. Подключить тип туда, где движок заполняет `demo_api_t` (C-владелец колбэков записи/воспроизведения демок); семантику возвращаемых `i32` у `Is*` (truthy/0) не менять на `bool`/`qboolean` — в C именно `int`.
- Осторожно при переименовании: поле `IsPlayingback` — опечатка оригинала, но это ABI-имя поля; переименовывать только синхронно с C-стороной.
