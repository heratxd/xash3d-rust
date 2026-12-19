# W3-B101 — xash3d/loader/wine/debugtools.h

Порт одного заголовка (71 строка) в Rust, без зависимостей
(package `w3_b101`, edition 2021). Только этот батч; `cargo test` в PASS 1
не запускался — проверка на стороне оркестратора.

## API

### Enum и биты каналов

- `DEBUG_CLASS` — `#[repr(i32)]`-enum, значения как в C:
  `DBCL_FIXME=0, DBCL_ERR=1, DBCL_WARN=2, DBCL_TRACE=3, DBCL_COUNT=4`
  (последний — сентинел, не класс). `DEBUG_CLASS::mask()` — `1 << класс`.
- Функции (все `unsafe`, `dbch: *const/*mut c_char`, читают/пишут `[0]`):
  - `get_debugging_trace/warn/fixme/err(dbch) -> c_int` и общий
    `get_debugging(dbcl, dbch) -> c_int` — аналоги `GET_DEBUGGING_*` /
    `GET_DEBUGGING`;
  - `set_debugging(dbcl, dbch, on: bool) -> c_char` — `SET_DEBUGGING`,
    возвращает новое значение первого байта (как тернарник в C).
- Макросы с точными C-именами: `GET_DEBUGGING_trace!`, `GET_DEBUGGING_warn!`,
  `GET_DEBUGGING_fixme!`, `GET_DEBUGGING_err!`, `GET_DEBUGGING!`,
  `SET_DEBUGGING!`. `GET_DEBUGGING!` принимает литеральные токены
  (`trace`/`TRACE`/`DBCL_TRACE`, `warn`…, `err`…, `fixme`…) или выражение
  `DEBUG_CLASS` (токен-пастинг `GET_DEBUGGING_##dbcl` в Rust недоступен).

### NO_TRACE_MSGS / NO_DEBUG_MSGS

- Реальный `xash3d/loader/config.h` эти макросы не определяет — активна
  ветка с масками. Альтернативные ветки (возврат `0`, аргумент не
  вычисляется) моделированы feature `no_trace_msgs` / `no_debug_msgs`
  (по умолчанию выключены) у функций и макросов `GET_DEBUGGING_trace!` /
  `GET_DEBUGGING_warn!` / `GET_DEBUGGING_fixme!`. `GET_DEBUGGING_err!` и
  `SET_DEBUGGING` безусловны, как в C.

### Extern-функции (блок `unsafe extern "C"`, 11 шт.)

- `debugstr_an(LPCSTR, c_int) -> LPCSTR`, `debugstr_wn(LPCWSTR, c_int) -> LPCSTR`,
  `debugres_a(LPCSTR) -> LPCSTR`, `debugres_w(LPCWSTR) -> LPCSTR`,
  `debugstr_guid(*const GUID) -> LPCSTR`,
  `debugstr_hex_dump(*const c_void, c_int) -> LPCSTR`;
- `dbg_header_err/warn/fixme/trace(*const c_char, *const c_char) -> c_int`;
- `dbg_vprintf(*const c_char, va_list) -> c_int`.
- Inline-обёртки C: `pub unsafe fn debugstr_a(LPCSTR) -> LPCSTR` and
  `debugstr_w(LPCWSTR) -> LPCSTR` — делегаты с константой `80`.

### TRACE-группа (10 макросов + ядро)

- Ядро `TRACE!` — из соседнего `loader/debug.h` (батч W3-B084, dedup):
  `print!` при `debug_assertions`, иначе no-op.
- `WARN!`, `FIXME!` сворачиваются в `TRACE!` (C: `#define WARN TRACE` и т.д.).
- `TRACE_!(chan, …)`, `WARN_!(chan, …)`, `FIXME_!(chan, …)` — канал
  отбрасывается, далее `TRACE!`; `ERR_!(chan, …)` — безусловный `print!`.
  Форма вызова в Rust единая (аргументы после канала), т.к. C-форму
  `TRACE_(chan)(...)` макросом выразить нельзя.
- `ERR!` — безусловный `print!` (C `printf`).
- `TRACE_ON!(chan)`, `ERR_ON!(chan)` разворачиваются в литерал `1`
  (в Rust-условиях — `!= 0`).

### Объявление каналов (2 макроса)

- `DECLARE_DEBUG_CHANNEL!(dbch_<ch>)` — `extern "C" pub static mut …: [c_char; 0]`
  (неполный массив C; аргумент — полное имя, пастинг `dbch_##ch` недоступен).
- `DEFAULT_DEBUG_CHANNEL!(dbch_<ch>)` — то же плюс
  `static __dbch_default = addr_of!(dbch_<ch>)` (одно имя на модуль,
  как в C). FIX PASS W3-B101 (E0277): голый `*const c_char` не `Sync`,
  поэтому значение лежит в публичной `#[repr(transparent)]`-обёртке
  `DbchDefaultPtr(*const c_char)` с ручными `Send`/`Sync` (тот же
  адрес/layout, `new()`/`as_ptr()`); читатель берёт `.as_ptr()`/`.0`.

### dedup-типы (локальные, под замену каноническими при слиянии)

- `WCHAR = u16`, `LPCSTR = *const c_char`, `LPCWSTR = *const WCHAR` — windef.h.
- `va_list = *mut c_void` — `<stdarg.h>`, opaque alias (платформенное
  представление обязан подставить интегратор, см. NEEDS).
- `GUID` — в C здесь только forward-declaration `struct GUID;`; локально
  дан полный канонический layout (16 байт, как в W3-B082), помечен dedup.
- `TRACE!` — loader/debug.h (W3-B084).

Тесты в `src/lib.rs` (8): значения/маски enum, геттеры битов (cfg-aware
под feature), `set_debugging`, макросы GET/SET и диспетчер, `TRACE_ON/ERR_ON`,
разворачивание всех лог-макросов, `DEFAULT_DEBUG_CHANNEL!` (с тестовым
`#[no_mangle]`-определением символа канала), layout dedup-типов.
Extern-функции в тестах не вызываются (определений в заголовке нет).

## NEEDS

1. **Линковка с оригиналом**: определения `debugstr_an`,
   `debugstr_wn`, `debugres_a`, `debugres_w`, `debugstr_guid`,
   `debugstr_hex_dump`, `dbg_header_err/warn/fixme/trace`, `dbg_vprintf`
   живут в Wine `debugtools.c` (в дереве loader отсутствует); без них
   вызовы дадут undefined symbol, крейт компилируется как набор объявлений.
2. **dedup при интеграции**: заменить локальные `WCHAR`/`LPCSTR`/`LPCWSTR`
   (windef.h), `GUID` (общий GUID, W3-B082), `va_list` (платформенное
   SysV-представление вместо `*mut c_void`), `TRACE!` (debug.h, W3-B084) —
   одним каноническим экземпляром каждого; при слиянии с W3-B084 убрать
   дубль `TRACE!`.
3. **Feature-ветки**: `no_trace_msgs`/`no_debug_msgs` — эквивалент
   `NO_TRACE_MSGS`/`NO_DEBUG_MSGS` из config.h; если интегратор не станет
   их включать, ветки возврата `0` можно вырезать вместе с feature.
4. **Макрос-отклонения от C** (осознанные, задокументированы в lib.rs):
   нет токен-пастинга (`GET_DEBUGGING!` по литералам/`DEBUG_CLASS`,
   `DECLARE/DEFAULT_DEBUG_CHANNEL!` по полному имени `dbch_<ch>`),
   канальные TRACE-макросы принимают аргументы после канала,
   `SET_DEBUGGING!` ждёт `bool` вместо int, `TRACE_ON!/ERR_ON!` = `1`
   (нужен `!= 0` в условиях).
5. **PASS 1**: файлы только записаны в `batches/W3-B101/`; сборка/тесты —
   на стороне оркестратора.

## FIX PASS (W3-B101)

- Ошибка: E0277 `*const i8 cannot be shared between threads safely` в
  `DEFAULT_DEBUG_CHANNEL!` (`static __dbch_default: *const c_char`).
- Фикс: только эта папка, семантика сохранена — адрес канала и
  инициализация те же, тип статика заменён на `DbchDefaultPtr`
  (обёртка с `unsafe impl Send/Sync`; разыменование по-прежнему `unsafe`).
  Тестовый `default_ptr()` обновлён на `.as_ptr()`, в тест добавлены
  проверки `Send+Sync` и размера обёртки.
- Проверка: `cargo test` — 8 passed, 0 failed; дополнительно
  `cargo test --features no_trace_msgs,no_debug_msgs` — 8 passed.
  Остаются 2 давних warning `unused_unsafe` в тестах (не ошибки).
