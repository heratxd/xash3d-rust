# W3-B070 — `xash3d/engine/platform/android/android-main.h` → Rust (standalone crate `w3_b070`)

Крейт: `batches/W3-B070/` (`w3_b070`, edition 2021, **zero deps**, только `std`).
Код: `src/lib.rs`. Тронут только `batches/W3-B070/`. PASS 1: файлы только,
`cargo test` гоняет оркестратор централизованно.

Исходник: 48 строк, `#pragma once` + include guard; структур, констант,
макросов и тел в заголовке нет — только объявления функций.

## Public API: 23 items

- **20 `pub fn` в `extern "C"`** (имена — точные C-имена символов):
  - mobility interface (стр. 19–25, 3): `Android_Vibrate`, `Android_GetNativeObject`, `Android_ShellExecute`;
  - android_nosdl.c (стр. 27–46, 17): `Android_SwapBuffers`, `Android_GetScreenRes`, `Android_Init`, `Android_EnableTextInput`, `Android_RunEvents`, `Android_MessageBox`, `Android_SwapInterval`, `Android_InitGL`, `Android_ShutdownGL`, `Android_GetAndroidID`, `Android_LoadID`, `Android_SaveID`, `Android_SetTitle`, `Android_SetIcon`, `Android_MouseMove`, `Android_ShowMouse`, `Android_AddMove`.
- **1 `pub type`**: `qboolean` (dep-тип, см. ниже).
- **2 `pub const`**: `QFALSE`/`QTRUE` (dep-зеркало enum `qboolean`: 0/1).

### Маппинг типов (exact, ABI `repr(C)`)

| C | Rust |
|---|---|
| `float` / `float *` | `c_float` / `*mut c_float` |
| `int` / `int *` | `c_int` / `*mut c_int` |
| `char` (flags в `Android_Vibrate`) | `c_char` (следует платформенному C `char`, в т.ч. Android/ARM) |
| `const char *` | `*const c_char` |
| `void *` (возврат `Android_GetNativeObject`) | `*mut c_void` |
| `void` / `(void)` | `()` |
| `qboolean` | `qboolean = c_int` (см. NEEDS) |
| `()` у `Android_SwapBuffers`/`Android_InitGL`/`Android_ShutdownGL` | `()` — в C17 «аргументы не специфицированы», но определения в `android_nosdl.c` аргументов не принимают |

## Dep types (local, dedup)

- `qboolean`, `QFALSE`, `QTRUE` — из `xash3d/common/xash3d_types.h`
  (`typedef enum { false, true } qboolean;`, в C++ — `typedef int qboolean;`).
  По ABI это `int`, не 1-байтный Rust `bool`, поэтому локально `= c_int`,
  значения 0/1. Помечены `integrator: dedup with types.rs` — при слиянии
  заменить каноническим типом (и сверить, что канон для FFI тоже `c_int`,
  а не `bool`).

## Android-only

Все 20 функций реализованы в `engine/platform/android/android_nosdl.c`
(проверено: `Android_Vibrate`/`Android_GetNativeObject`/`Android_ShellExecute`
там же, стр. 946/957/1114; вызываются из `cl_mobile.c`/`system.c`).
На не-Android хосте символов нет: объявление компилируется, а линковка
вызывающего кода упадёт. Тела в этот батч не портируются (заголовочный батч).

## Не портировано

- Include guard `ANDROID_MAIN_H` / `#pragma once` — не API.
- Определений функций нет в заголовке — портировать нечего; тел-стабов
  (`todo!`) не выдумывал.

## NEEDS (для integrator)

1. **Dedup** `qboolean`/`QFALSE`/`QTRUE` с `types.rs`; подтвердить ABI:
   C `qboolean` = enum/int (4 байта), для FFI нужен `c_int`, не `bool`.
2. **Android-реализация**: прилинковать порт `android_nosdl.c` (все 20
   символов) при Android-сборке; на прочих платформах — стабы/исключение
   этого модуля из сборки, иначе undefined symbol у вызывающих.
3. Строки `const char*`/`char*`-контракты (NUL-терминация, nullability)
   остаются на вызывающем, как в C; safe-обёрток в заголовке нет.

## Тесты

Inline `#[cfg(test)]` (3): размер/выравнивание `qboolean` == `c_int` == 4,
значения `QFALSE`/`QTRUE` (0/1), размеры `c_float`/`c_int`.
На сами Android-символы тесты не ссылаются (вне Android линковка невозможна);
сигнатуры extern-блока проверяет компилятор при сборке крейта.
