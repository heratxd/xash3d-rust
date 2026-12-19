# W3-B125 — loader/wine/winreg.h

Порт: `/home/heratxd/dev/xash3drust/xash3d/loader/wine/winreg.h` (49 строк) → `w3_b125`, edition 2021, zero deps. PASS 1: только файлы, `cargo test` не запускался (центральный прогон оркестратора).

## API done

- Константы корневых ключей (7, тип `HKEY`, winreg.h:22-28, порядок и значения дословно): `HKEY_CLASSES_ROOT=0x80000000`, `HKEY_CURRENT_USER=0x80000001`, `HKEY_LOCAL_MACHINE=0x80000002`, `HKEY_USERS=0x80000003`, `HKEY_PERFORMANCE_DATA=0x80000004`, `HKEY_CURRENT_CONFIG=0x80000005`, `HKEY_DYN_DATA=0x80000006`.
- Структуры (`#[repr(C)]`, поля и порядок — как в C):
  - `VALENTA { ve_valuename: LPSTR, ve_valuelen: DWORD, ve_valueptr: DWORD_PTR, ve_type: DWORD }` (winreg.h:33-38, тег `value_entA`) + алиас `PVALENTA = *mut VALENTA`.
  - `VALENTW { ve_valuename: LPWSTR, ve_valuelen: DWORD, ve_valueptr: DWORD_PTR, ve_type: DWORD }` (winreg.h:40-45, тег `value_entW`) + алиас `PVALENTW = *mut VALENTW`.
  - Layout на LP64 (Linux x86_64, `DWORD=c_ulong`, `DWORD_PTR=usize`): поля на смещениях 0/8/16/24, размер 32, выравнивание 8 (проверяется тестом под этим cfg).
- Собственный typedef файла: `REGSAM = ACCESS_MASK` (winreg.h:47).
- Dedup-типы (локальные копии из подключаемых заголовков, помечены `integrator: dedup` в коде): `CHAR=c_char` (windef.h:141), `WCHAR=u16` (:147), `UINT=c_uint` (:133), `HANDLE=UINT` (:164, ветка без `STRICT`), `HKEY=HANDLE` (`DECLARE_HANDLE(HKEY)`, :260), `DWORD=c_ulong` (:135, `unsigned long`), `DWORD_PTR=usize` (basetsd.h:125 `__uint64` при `_WIN64` / :145 `__uint32` без него — здесь указательного размера, см. NEEDS), `LPSTR=*mut CHAR` (:199), `LPWSTR=*mut WCHAR` (:203), `ACCESS_MASK=DWORD` (winnt.h:2074).
- Не портировано намеренно: закомментированный в C блок `SHELL_ERROR_*` (winreg.h:10-20, значения 0L..8L перечислены в doc-комментарии `src/lib.rs`); функций в файле нет — `extern`-блок не заводился.
- Тесты (5, в `src/lib.rs`): точные значения и последовательность 7 корневых ключей; размеры dedup-алиасов (`HKEY`/`HANDLE`/`REGSAM`/`DWORD`/`LPSTR`/`LPWSTR`/`DWORD_PTR`/указатели); порядок полей и равенство layout `VALENTA`/`VALENTW` (смещения через `offset_of!`); точный layout 0/8/16/24, размер 32, align 8 под `cfg(all(linux, 64-bit))`; `Default` = нули/null.

## NEEDS

- **Dedup**: все типы из windef.h/basetsd.h/winnt.h выше повторены локально с пометкой `integrator: dedup` — при слиянии заменить каноническими из общего windef/libc-слоя мейн-крейта. Особое внимание:
  - `HKEY`/`HANDLE`: здесь не-STRICT форма `UINT` (`STRICT` в дереве loader'а нигде не задаётся; при `STRICT` `HKEY` — указатель на непрозрачную структуру `HKEY__`, windef.h:228-232,162). В STRICT-портах соседних батчей (напр. W3-B104/W3-B086) `HANDLE` может оказаться `*mut c_void` — интегратору выбрать канонический вариант.
  - `DWORD`: здесь хостовый `c_ulong` (LP64, как собирается loader; как в W3-B102/W3-B111). Не путать с 32-битным Win32-`DWORD=u32` на границе к настоящим MS DLL.
  - `DWORD_PTR`: в `basetsd.h` ширина зависит от `_WIN64` (`__uint64`, строка 125) vs без него (`__uint32`, строка 145); `_WIN64` в Linux-сборке loader'а не определён, т.е. фактическая C-ветка там — `u32`. Здесь взят указательного размера `usize` (прокси по ширине указателя, как top-level в W3-B100, где ветка выбирается по `target_pointer_width`). Интегратору при дедупликации решить: канонический `DWORD_PTR` мейн-крейта (тогда layout `VALENT*` на LP64-Linux с `DWORD=c_ulong` по-прежнему 32 байта, но тип `ve_valueptr` станет `u32`, а на Win64-границе `u64`).
- **Функции реестра отсутствуют в оригинале этого файла**: объявления `RegOpenKeyEx*`/`RegEnumValue*`/`RegQueryValueEx*` и пр. живут в `wine/winbase.h`/`winnt.h` и `loader/registry.h` (реализации — `loader/registry.c`, см. порт W3-B095; экспортируемые обёртки — `loader/win32.c`). В этом крейте их нет и не выдумывались; интегратору либо портировать те заголовки, либо линковать символы с loader-объекта поверх сигнатур оттуда.
- `PHKEY`/`LPHKEY` (макрос `DECLARE_HANDLE` в windef.h:234-237) в `winreg.h` не используются — не вводились; при необходимости добавить каноническим слоем.
- Тесты (PASS 1): файлы только записаны, `cargo test` не запускался — проверка на стороне оркестратора.
