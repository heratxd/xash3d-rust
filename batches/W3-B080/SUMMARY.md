# W3-B080 — con_win.c → Rust (PASS 1)

Источник: `xash3d/engine/platform/win32/con_win.c` (447 строк, весь под `#ifdef XASH_W32CON`).
Цель: `batches/W3-B080/` (пакет `w3_b080`, edition 2021, ноль зависимостей, `src/lib.rs`).
PASS 1: только записаны файлы; центральный `cargo test` — за оркестратором.

## Сделано (REAL)

- Константы: `SYSCONSOLE="XashConsole"`, `COMMAND_HISTORY=64`, ID контролов
  (SUBMIT=1, QUIT_ON_ESCAPE=2, INPUT=109, EDIT=110, ICON=101), WM_/EM_/VK_/SW_-коды,
  `rgb()` (как макрос `RGB`), пороги `OUT_LEN_LIMIT=0x7fff`, `TITLE_LEN=64`.
- Чистая раскладка окна `console_layout(host_type, version)`: ветки normal
  (536×364, Fixedsys 8, `Xash3D FWGS {version}`) и dedicated (640×392, System 14,
  `Xash3D FWGS Dedicated Server`), заголовок обрезан до 63 байт.
- Логика строки ввода — полностью реальная:
  - `submit_line`: дописывание в `consoleText` с запасом 5 + `"\n"`, обрезка до
    `MAX_STRING-1`, запись в историю, сдвиг `nextHistoryLine/historyLine`.
  - `history_up/history_down` (VK_UP/VK_DOWN с C-кворками: UP при пустой истории
    всё равно «обработан» и ставит пустую строку; DOWN с последней сохранённой
    ведёт в пустой слот `line % 64`; wrap на 64).
  - `input` (`Wcon_Input`): пусто → `None`, иначе копия в `returnedText` + очистка.
  - `key_event`: VK_TAB через бэкенд-автодополнение, VK_UP/VK_DOWN через историю.
- `print` (`Wcon_Print`): реальный подсчёт `out_len` и сброс при `>= 0x7fff`
  (выделение всего буфера), остальное — вызовы бэкенда.
- `wnd_proc` / `input_line_proc`: реальная диспетчерская логика сообщений
  (WM_CLOSE фатал/не фатал, WM_COMMAND/SUBMIT_ID, WM_HOTKEY Esc, WM_CTLCOLORSTATIC
  только для буфера, WM_CREATE кисть, WM_KILLFOCUS рефокус, WM_CHAR Enter=13
  не при `HOST_ERR_FATAL`, KeyUp не перехватывается) — Win32-вызовы делегированы.
- `show_console`, `destroy_console` (обнуление хэндлов, безусловный `UnregisterClass`),
  `disable_input`/`clear` (только dedicated), `set_input_text`, `register_hotkeys`,
  `truncate_to` — реальная логика с гардами как в C.
- `init` — no-op, как пустое тело `Wcon_Init` в оригинале.

## Stub (trait `WinConBackend`, все дефолты `todo!()`)

Весь Win32: `set_focus/set_foreground_window/send_message/set_window_text/
get_window_text/enable/set_selection/replace_selection/line_scroll/scroll_caret/
update_window/show_window/destroy_window/delete_object/post_quit_message/
create_solid_brush/set_bk_color/set_text_color/def_window_proc/call_window_proc/
register_hot_key/unregister_class`, движковое: `msg`, `sys_quit`, `auto_complete`.
Последовательность создания окон `Wcon_CreateConsole` (RegisterClass,
AdjustWindowRect, CreateWindowEx×4, CreateFont, SetWindowLong, показ/фокус) —
одним методом `create_console_windows(layout, show_always) -> Option<CreatedWindows>`
(дефолт `todo!()`); свой код только назначает хэндлы/размеры/`status`.
Пустой `StubBackend` — любой вызов паникует `todo!()`.

## Linux-нота

Файл целиком под `#ifdef XASH_W32CON`: на Linux этот бэкенд не собирается,
консоль — SDL/терминальная. Трейт+`todo!()` здесь только чтобы крейт компилировался
и тестировался на Linux; реальная WinAPI-реализация — PASS 2 под `#[cfg(windows)]`,
на Linux-таргете не линкуется.

## NEEDS (PASS 2 / склейка)

- Реализация `WinConBackend` через Win32 (`#[cfg(windows)]`, без внешних крейтов
  либо с подключением winapi-стиля FFI в воркспейсе — решение оркестратора).
- Глобальный инстанс вместо `static WinConData s_wcd` + регистрация в движке;
  прокидывание `host.type/host.state/hInst/XASH_VERSION/Sys_CheckParm("-nowcon")`.
- DEDUP-типы при склейке: `HWND/HBRUSH/HFONT/HINSTANCE` (=`usize`, 0=NULL),
  `HostType` (`host.type`), `host_fatal` (`host.state == HOST_ERR_FATAL`),
  `MAX_STRING=256` (`string` из common.h), `WndProcHandle`.
- API расхождения с C: `Wcon_Input` возвращает `Option<String>` (не `char*`),
  `Cmd_AutoComplete` — `auto_complete(&str) -> String` (в C правка буфера на месте),
  `EM_REPLACESEL` с текстом — отдельный метод `replace_selection` (не `LPARAM`).
- Тесты: 17 unit-тестов в `src/lib.rs` на фейковом бэкенде (submit/history/tab/
  print-overflow/layout/wndproc/input_line_proc/guards/create/show/destroy).

## REALIZATION (Linux desktop, W3-B080)

Before: в файле было **не 5, а 26 stub-дефолтов** на трейте `WinConBackend`
(проверено; «26 methods» из брифа — верно, «5» — нет). После: **0 stub-макросов**
во всём crate (grep по `src/lib.rs` пуст), 26/26 методов переопределены в
конкретном [`PosixConBackend`] (алиас `LinuxConBackend`). Публичный API PASS 1
и все прежние тесты сохранены; дефолты трейта заменены нейтральными реальными
телами (void — no-op, возвращающие — `0`/пусто/`None`, `msg` — stdout,
`auto_complete` — тождество), поэтому `StubBackend` больше не паникует.

### Чем реализован бэкенд

- Настоящий POSIX FFI без внешних крейтов (`Cargo.toml` не тронут, 0 зависимостей):
  `extern "C"` — `tcgetattr`/`tcsetattr`/`read`/`write`/`isatty` (+ `__errno_location`
  только на gnu), `#[repr(C)] TermiosState` (Linux layout), чистый `cfmakeraw`
  в `make_raw_termios` (сброс BRKINT/ICRNL/INPCK/ISTRIP/IXON/OPOST, CS8, без
  ECHO/ICANON/IEXTEN/ISIG, `VMIN=1/VTIME=0`).
- Inherent API: `new`/`with_fds(input, output)`/`with_completions`,
  `is_tty_input`/`is_tty_output` (`isatty`), `enable_raw_mode` (на не-tty —
  `Err(Io(ENOTTY))`, без паники), `restore_mode`, `write_output` (цикл `write`
  с частичной записью и повтором на `EINTR`), `read_byte`/`read_line_input`
  (`read`, EOF/`\n`, сброс `\r`), `complete_prefix`, RAII-восстановление termios
  в `Drop`. Ошибки — `ConBackendError::{Io(errno), Unsupported(&str)}` (+`errno()`,
  `ENOSYS` для unsupported); trait-методы (сигнатуры PASS 1 без `Result`) пишут
  ошибку в `pub last_error` и возвращают нейтральное значение.

### Per-method (26/26 в `PosixConBackend`)

| Метод trait'а | Реализация на Linux | Статус |
|---|---|---|
| `set_focus` | нет оконного фокуса → Unsupported в `last_error` | err-тело |
| `set_foreground_window` | то же | err-тело |
| `send_message` | `EM_SETSEL` → `cursor`/`selection`; остальное → Unsupported, `0` | real (частично) |
| `set_window_text` | `input_line` (обрезка до буфера ввода) + курсор в конец | real |
| `get_window_text` | копия `input_line`, обрезка `buf_len-1` (C-семантика с NUL) | real |
| `enable` | `input_enabled` (dedicated `Wcon_DisableInput`) | real |
| `set_selection` | `selection=(start,end)` (терминал выделение не рисует) | real |
| `replace_selection` | `write_output(fd, text)` — путь `Wcon_Print` | real FFI |
| `line_scroll` | `last_scroll_lines`; терминал скроллится сам при `\n` | real |
| `scroll_caret` | счётчик `caret_scrolls`; каретка после вывода всегда видна | real |
| `update_window` | `write` не буферизован — перерисовывать нечего | real |
| `show_window` | `visible = cmd != SW_HIDE` | real |
| `destroy_window` | если raw — реальный `restore_mode`; иначе Unsupported | real/err-тело |
| `delete_object` | GDI-объектов нет → Unsupported | err-тело |
| `post_quit_message` | `quit_requested=true`, `quit_code=code` | real |
| `sys_quit` | `quit_requested=true` (движок-склейка превращает в quit) | real |
| `create_solid_brush` | `last_brush_color=color`, Unsupported, возврат `0` (NULL) | err-тело |
| `set_bk_color` | `bk_color` (состояние; ANSI не эмитируются) | real |
| `set_text_color` | `text_color` (состояние) | real |
| `def_window_proc` | Unsupported, `0` | err-тело |
| `call_window_proc` | Unsupported, `0` | err-тело |
| `register_hot_key` | `(id,modifiers,vk)` в `hotkey`; Esc-quit ловится байтом 0x1b в raw | real |
| `unregister_class` | класс не регистрировался → Unsupported | err-тело |
| `msg` | `write_output(fd, text)` — `>`-эхо Enter идёт сюда же | real FFI |
| `auto_complete` | общий префикс по `completions` (длиннее ввода), иначе ввод как есть | real |
| `create_console_windows` | окон не создаём (Linux — терминал), Unsupported, `None` | err-тело |

Итого: 2 real FFI-вывода, 15 real-state/logic (+частично `send_message`),
9 err-тел; `destroy_window` — гибрид (restore при raw, err-тело иначе).

### Windows (`#[cfg(windows)]`)

Модуль `win32_ffi` — 23 документированные `extern "system"`-сигнатуры под
методы трейта и последовательность `Wcon_CreateConsole` (`SetFocus`,
`SetForegroundWindow`, `SendMessageA`, `SetWindowTextA`, `GetWindowTextA`,
`EnableWindow`, `UpdateWindow`, `ShowWindow`, `DestroyWindow`, `DeleteObject`,
`PostQuitMessage`, `CreateSolidBrush`, `SetBkColor`, `SetTextColor`,
`DefWindowProcA`, `CallWindowProcA`, `RegisterHotKey`, `UnregisterClassA`,
`RegisterClassA`, `AdjustWindowRect`, `CreateWindowExA`, `CreateFontA`,
`SetWindowLongA`). На Linux не компилируется/не линкуется; тело Win32-бэкенда
через них — дальнейший PASS. Нюансы: `make_raw_termios` чистит `OPOST`, поэтому
в raw-режиме выводящему коду нужен `\r\n`; `clear()` WinConData на терминале
выводит пустую строку (scrollback не стирается) — ANSI-очистка не делалась.

### Тесты

`CARGO_TARGET_DIR=/tmp/opencode/real-w3b080 cargo test` — GREEN, дословно:
23 passed (17 прежних PASS 1 + 6 новых POSIX), 0 failed, без варнингов.
Новые: запись `msg`/`replace_selection` через настоящий `write` в файл-fd,
`read_line_input`/`read_byte` через настоящий `read`, raw-mode на не-tty →
`Err(ENOTTY)` + чистый `make_raw_termios`, маппинг input-line/enable/selection
и unsupported-возвраты оконных методов, автодополнение по общему префиксу,
интеграция `WinConData<PosixConBackend>` (print + Enter-submit в файл-fd).
