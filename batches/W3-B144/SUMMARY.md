# W3-B144 — xash3d/mainui/Utils.cpp (626) + Utils.h (268)

Порт в Rust, ZERO deps, `package w3_b144`, edition 2021, только `src/lib.rs`.
Чистые хелперы — настоящие, с багами оригинала там, где поведение определено.
Движковые зависимости — локальные трейты/минимальные типы, все помечены `dedup`.

## API done (REAL)

- Цвета/математика (Utils.h:32-33, 74-129): `rad2deg`, `deg2rad`, `alpha/red/green/blue`,
  `pack_rgba`, `pack_rgb`, `unpack_rgb -> (r,g,b)`, `unpack_rgba -> (r,g,b,a)`,
  `pack_alpha`, `unpack_alpha`, `interp_val`, `interp_color`, `remap_val`;
  `bound` (Primitive.h:29) — дубликат, dedup. `G_I_COLOR_TABLE` (значения из BaseMenu.cpp:81-91).
- Константы: `MAX_INFO_STRING=256`, `CS_SIZE=64`, `CS_TIME=16`, `MAX_SCOREBOARDNAME=32`;
  коды клавиш из `engine/keydefs.h` (вкл. K_A_BUTTON=207/K_B_BUTTON=208, порядок K_MOUSE2=243/K_MOUSE3=242).
- Строки с цветом: `is_color_string(_at)`, `colorstrcmp`, `colorstricmp` (Option вместо NULL,
  байты >=0x80 — знаковый char как в C++ на x86), `stricmp`, `color_str_len<E: UtfCharEngine>`
  + `color_str_len_local`/`color_strlen`, `color_prefix_count` (+ алиас с опечаткой `color_prexfix_count`).
- `string_copy -> Option<String>`, `com_file_base`/`com_file_base_bytes`/`com_file_base_into`
  (алгоритм Utils.cpp:213-247 один в один, вкл. ".hidden" -> ""), `info_value_for_key(_bytes)`
  (возврат — срез исходника вместо двух статических буферов), `q_strncpy`/`q_strncpy_str`
  (Utils.h:153-180 один в один: всегда NUL-терминирует, возвращает strlen(src)).
- UTF: `UtfProcessor::process_char` (FWGS-машина Utils.cpp:435-501 со всеми краями:
  `k=m=-1` при завершении, байты 0x80..0xBF в стартовом состоянии), `con_utf_process_char`
  (thread-local вместо static), `con_utf_process_char_no_fwgs` + `TABLE_CP1251[64]`,
  `con_utf_move_left`, `con_utf_move_right`.
- `ui_fade_alpha(start, end, now)` + `ui_fade_alpha_with_globals`, `screen_width/height`.
- `names::check_is_name_valid` + обёртка `check_is_name_valid` (7 запрещённых имён,
  подстрочные — case-sensitive strstr, остальные — ASCII stricmp), `key::{is_escape,is_enter,is_left_mouse,is_mouse}`.
- `com_escape_command(old, len, scripting) -> Vec<u8>` (без финального NUL) +
  `com_escape_command_into` (в буфер, с NUL) + `com_escape_command_with_engine` (cvar `cmd_scripting`).
- Assert: `format_assert_failed` (чистый), `dbg_assert_function<E>` (Host_Error через трейт),
  макросы `ui_assert!`/`ui_assert_sz!` (panic вместо Host_Error).
- BMP (минимальный срез Utils.cpp:384-411 + конструктор BMPUtils.h:59-87): `BmpHeader`
  (packed 54 байта, LE, `from_bytes`/`to_bytes`), `Bmp` (= `CBMP`): `new`, `load_file<E>`,
  `get_bitmap(_bytes)`, `get_bitmap_hdr`, `get_texture_data(_size)`, `get_palette_data`.
- Типы: `UiGlobalVars{scr_width,scr_height,time}`, `UiStatic{text_input}`, `NetAdr` — dedup-срезы.

## API stub (только контракты, реализаций в Utils.cpp нет)

- Трейт `EngineFuncs` (dedup `EngFuncs`): `compare_file_time`, `key_get_binding`,
  `get_cvar_float`, `enable_text_input`, `com_load_file`, `com_free_file`,
  `host_error` (default = panic). На нём: `com_compare_saves` (порядок аргументов
  перевёрнут как в C++), `key_get_key` (0..256), `ui_enable_text_input`.
- Трейт `UtfCharEngine`: `utf_process_char` (реальная реализация есть только для `UtfProcessor`).
- Трейт `UiExports` (dedup): 19 экспортов `UI_*`/`L`/`UI_LoadCustomStrings`/`UI_FreeCustomStrings`
  из Utils.h:50-65,145-147 — объявление без реализаций (живут в BaseMenu.cpp и др. батчах).

## NEEDS

- `bound`, `Bmp`/`BmpHeader`, `NetAdr`, `UiGlobalVars`, `UiStatic`, `G_I_COLOR_TABLE`,
  коды клавиш, `EngineFuncs`/`UtfCharEngine` — dedup-дубли соседних пар
  (Primitive.h, BMPUtils.h, netadr.h, keydefs.h, enginecallback_menu.h, BaseMenu.h/.cpp).
  При интеграции оставить по одному каноническому определению; здесь — минимальные срезы.
- `CBMP::Increase`/`RemapLogo` (BMPUtils.h:91-147) не портированы — это батч BMPUtils.
- `ColorStrlen` в оригинале скармливает движку символ *после* `p++` (Utils.cpp:138-140):
  ASCII-строка даёт len-1. Портировано как есть и покрыто тестом; при желании чинить —
  отдельной правкой с пометкой о расхождении с C++.
- `UtfCharEngine` в C++ — движковая `EngFuncs::UtfProcessChar` (глобальное состояние).
  Локальная `UtfProcessor` повторяет алгоритм из Utils.cpp; если движковая версия
  разойдётся — адаптировать на стороне EngineFuncs. `con_utf_process_char` — thread-local,
  в C++ состояние process-global: расхождение при многопоточных вызовах.
- Отступления ради безопасности (в C++ — UB): `com_file_base("")` -> "" (было in[-1]);
  `info_value_for_key` усекает ключ/значение до 255 байт (было переполнение буфера 256),
  `&str`-вариант может вернуть "" при разрезе UTF-символа усечением; `com_file_base_into` и
  `com_escape_command_into` усекают под буфер вместо записи за него; `Bmp::load_file`
  отклоняет отрицательную высоту и копирует не больше нового битмапа (C++: memcpy без
  проверки размера), на ошибках Vec дропается вместо утечки через ранний return без COM_FreeFile.
- `ui_assert!`/`ui_assert_sz!` делают panic вместо Host_Error; `format_assert_failed` и
  `dbg_assert_function` повторяют текст sprintf один в один.
- Макросы FILE_GLOBAL/DLL_GLOBAL, register-хаки и `#ifdef __APPLE__` из Utils.h в Rust не переносятся.
- Тесты (PASS 1): файлы только записаны, `cargo test` не запускался — проверка на стороне оркестратора.
  Тестов внутри: 16 (MockEngine для трейтовых путей, кейсы по всем чистым функциям).

## DEDUP wave2

Канон: `xash3d-rs/xtypes` (`Point`/`Size`/`Rect`); зависимость `xtypes = { path = "../../xash3d-rs/xtypes" }` добавлена в `Cargo.toml` по правилам волны (не используется). `xtypes` и фасад не тронуты.

- **Заменено (0)**: нет — определений и использований `Point`/`Size`/`Rect` в файле нет (grep по `Point` — 0 совпадений).
- **Оставлено локально (0)**: нет таких типов.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W3-B144 cargo test`): `test result: ok. 16 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`).

## MAINUI MENU (2026-12-19, аудит)

Аудит против `Utils.cpp/.h`: REAL чистые хелперы (цвета, строки, UTF-декодер
`UtfProcessor`, con_utf_* свободные функции). Заглушек-todo нет (один
`unreachable!()` в закрытой ветке). Движок за трейтами `UtfCharEngine` и др.
Примечание: `con_utf_process_char` здесь thread-local, а тело B135 —
process-global CON_UTF_* (как C++ static): интегратору один вариант.
Интегратор: `UtfCharEngine` = B135 `EngFuncs::UtfProcessChar`; `ColorStrlen`
баг оригинала (len-1 на ASCII) сохранён.
Тесты: `16 passed; 0 failed; 0 ignored` (baseline).

## REMAINING audit+fix (2026-12-19)

Инвентарь: `grep todo!/unimplemented! src` = 0; единственный
`unreachable!()` — закрытая ветка (не стаб). Закрыто расхождение
Con_UTF: thread-local `CON_UTF_STATE` → global `Mutex<UtfProcessor>`
(канон — C++ process-static; W3-B135 держит такой же global-Mutex).
Добавлен `con_utf_reset()`. Интегратору: оставить ОДИН global из двух
(B135 `con_utf_process_char` или этот), `UtfProcessor` — локальный
декодер для `color_str_len`/тестов. Осталось (интегратор): трейты
`EngineFuncs`/`UtfCharEngine`/`UiExports` — контракты, тел нет по
построению; `CBMP::Increase/RemapLogo` — батч BMPUtils.
Проверка: `CARGO_TARGET_DIR=/tmp/opencode/rt-b144rem2 cargo test` —
`16 passed; 0 failed; 0 ignored` (+0 doc).

