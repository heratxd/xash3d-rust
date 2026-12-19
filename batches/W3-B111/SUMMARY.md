# W3-B111 — loader/wine/objbase.h

Порт: `/home/heratxd/dev/xash3drust/xash3d/loader/wine/objbase.h` (22 строки) → `w3_b111`, edition 2021, zero deps. PASS 1: только файлы, `cargo test` не запускался (центральный прогон оркестратора).

## API done

- `COINIT` (`#[repr(i32)]`, C: `typedef enum tagCOINIT`) — 4 варианта с точными значениями и порядком оригинала: `COINIT_APARTMENTTHREADED = 0x2`, `COINIT_MULTITHREADED = 0x0`, `COINIT_DISABLE_OLE1DDE = 0x4`, `COINIT_SPEED_OVER_MEMORY = 0x8`.
- Типы из `wine/windef.h` (dedup, помечены в коде): `DWORD = c_ulong` (`unsigned long`, windef.h:135), `LONG = c_long` (:138), `HRESULT = LONG` (:173), `LPVOID = *mut c_void` (:211, `VOID*`).
- Объявления функций блоком `extern "C"` с точными сигнатурами: `CoInitialize(LPVOID) -> HRESULT`, `CoInitializeEx(LPVOID, DWORD) -> HRESULT` (второй параметр в оригинале именно `DWORD dwCoinit`, не `COINIT` — сохранено), `CoUninitialize()`. `STDCALL` свёрнут в `extern "C"` (на x86_64-Linux `__stdcall__` — no-op, как в W3-B082/W3-B087).
- Тесты (4, в `src/lib.rs`): дискриминанты `COINIT` дословно (0x2/0x0/0x4/0x8), размер/выравнивание = `c_int`, комбинация флагов кастом в `DWORD`, размеры windef-алиасов = хостовые `c_ulong`/`c_long`/указатель.

## NEEDS

- Определения: тел в заголовке нет; реализация — `xash3d/loader/win32.c` (`expCoInitializeEx`/`expCoInitialize`/`expCoUninitialize` ~4042-4064 и экспортируемые `CoInitializeEx`/`CoInitialize`/`CoUninitialize` 4066+). Интегратору: либо линковать `extern`-объявления с loader-объектом, либо портировать тела win32.c поверх этих сигнатур.
- `STDCALL`: на 32-битной Windows-цели заменить `extern "C"` на `extern "stdcall"` (на x86_64-Linux разницы нет).
- Dedup-кандидаты (помечены `integrator: dedup`): `DWORD`/`LONG`/`HRESULT`/`LPVOID` → канонический windef-порт мейн-крейта (там же `VOID`); не путать с 32-битным Win32-`DWORD=u32`/`LONG=i32` на границе к настоящим MS DLL.
- Флаги `COINIT_*` в Rust-энуме — только именованные значения; комбинации в C собирались побитовым `|` и кастом в `DWORD` (в тестах — `as DWORD`), отдельная обёртка не заводилась, чтобы не изобретать API.
