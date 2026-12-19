# W3-B098 — xash3d/loader/wrapper.h

Порт одного заголовка (19 строк) в Rust, без зависимостей.

## API

- `reg386_t` — `#[repr(C)]`-структура из 8 полей `u32` в исходном порядке:
  `edi, esi, ebp, esp, ebx, edx, ecx, eax` (размер 32 байта, выравнивание 4).
- `wrapper_func_t` — алиас типа C-указателя на функцию:
  `unsafe extern "C" fn(*mut c_void, i32, *mut reg386_t, *mut u32) -> i32`
  (соответствует `int (*)(void*, int, reg386_t*, uint32_t*)`).
- Extern-статики (блок `unsafe extern "C"`):
  - `report_entry: wrapper_func_t`, `report_ret: wrapper_func_t` (`static mut`);
  - `wrapper_target: unsafe extern "C" fn()` (`static mut`, тип `void (*)(void)`).
- Extern-функции:
  - `wrapper() -> i32`;
  - `null_call() -> i32`.

Констант и макросов в исходнике нет (только include guard `MPLAYER_WRAPPER_H`
и `<inttypes.h>`).

## NEEDS

- Определения символов не портированы (в заголовке их нет): линковка должна
  предоставить оригинальные C/asm-объекты лоадера — `report_entry`,
  `report_ret`, `wrapper_target`, `wrapper`, `null_call`.
- Без линковки с оригиналом обращения к этим символам дадут undefined symbol;
  сам крейт компилируется как библиотека объявлений.
- Тесты (PASS 1): файлы только записаны, `cargo test` не запускался —
  проверка на стороне оркестратора.
