# W3-B134 — mainui/EngineCallback.cpp

Оригинал: `xash3d/mainui/EngineCallback.cpp` (95 строк) — 11 out-of-line функций `EngFuncs::` (класс объявлен в `enginecallback_menu.h`, его инлайн-обёртки — не этот файл). Крейт: `w3_b134`, edition 2021, ноль зависимостей.

## API done (REAL, 11 функций + 3 pure-хелпера)

Структура `EngineCallbacks<E, F, U>` — инстанс-аналог статического `EngFuncs`; поля зеркалят читаемые здесь куски `uiStatic` (`enable_alpha_factor`, `alpha_factor`, `h_console_font`), экран (`screen_width/height: f32` = макросы `ScreenWidth/ScreenHeight` из `gpGlobals`) и файловый static `color` → `text_color` (старт 0, как zero-init статика).

| C++ | Rust | Логика (REAL) |
|---|---|---|
| `PIC_Set` (20–26) | `pic_set` | `scale_alpha` при включённом факторе → `pfn_pic_set` |
| `FillRGBA` (28–34) | `fill_rgba` | то же → `pfn_fill_rgba` |
| `DrawLogo` (36–42) | `draw_logo` | при `enable_alpha_factor` — ранний `return` без вызова; иначе форвард |
| `DrawCharacter` (45–48) | `draw_character` | прямой форвард; alpha-фактор к `ul_rgba` НЕ применяется (как в оригинале) |
| `DrawSetTextColor` (52–55) | `draw_set_text_color` | `text_color = pack_rgba(r,g,b,alpha)` |
| `DrawConsoleString` (57–69) | `draw_console_string` | геометрия `remaining_size` до правого/нижнего края, `char_sz = get_font_tall(h_console_font)`, сохранённый цвет, `QM_TOPLEFT`, возврат результата `draw_string` |
| `ConsoleStringLen` (71–74) | `console_string_len` | делегат в `get_text_size`, out-параметры C++ → кортеж `(length, height)` |
| `ConsoleCharacterHeight` (76–79) | `console_character_height` | делегат в `get_font_tall` |
| `UtfProcessChar` (81–85) | `utf_process_char` | дословный форвард |
| `UtfMoveLeft` (87–90) | `utf_move_left` | дословный форвард |
| `UtfMoveRight` (92–95) | `utf_move_right` | дословный форвард |

Pure-хелперы (REAL, вынесены из тел функций): `pack_rgba` (стр. 54, `PackRGBA`), `scale_alpha` (стр. 23/31: `int *= float` → float-умножение + усечение к `int`), `remaining_size` (стр. 63–64: `ScreenWidth - pt.x` в `int`-поле → усечение из `f32`, что отрицательные размеры при выходе за край сохранены).

Минимальные типы с пометкой `// dedup:` в коде: `Point`/`Size` (`Primitive.h`, только поля), `HImage = i32` (`menu_int.h`), `HFont = i32` (`font/FontRenderer.h`), `QM_TOPLEFT = 5` (`Primitive.h`), `pack_rgba` (`Utils.h`), три поля `uiStatic_t` (`BaseMenu.h`). Плюс `DEFAULT_ALPHA = 255` — дефолты `a`/`alpha` из заголовка (в Rust дефолтов параметров нет, вызывающий передаёт явно).

## Stub (todo() за трейтами, 10 методов)

- `EngineRenderer` (4): `pfn_pic_set`, `pfn_fill_rgba`, `pfn_draw_logo`, `pfn_draw_character` — `engfuncs.pfn*` из движка.
- `ConsoleFontBackend` (3): `get_font_tall`, `get_text_size` (`CFontManager`/`g_FontMgr`), `draw_string` (`UI_DrawString`, BaseMenu).
- `UtfFuncs` (3): `con_utf_process_char`, `con_utf_move_left`, `con_utf_move_right` (`Utils.cpp`).
- Пустые реализации `TodoEngineRenderer` / `TodoConsoleFontBackend` / `TodoUtfFuncs` + алиас `TodoEngineCallbacks::with_todo_backends(w, h)`; любой вызов через них — паника `todo()` с именем метода.

Тесты (13): фейковые бэкенды проверяют реальную логику (масштаб/усечение альфы, подавление логотипа, немасштабируемость `DrawCharacter`, геометрия/цвет/`QM_TOPLEFT` консольной строки, форвард UTF) и паникуемость трёх `Todo*`-стабов. Запуск — центральный `cargo test` оркестратора (PASS 1).

## NEEDS

- Интегратор линкует реальные бэкенды: таблицу `ui_enginefuncs_t` (`pfnPIC_Set`/`pfnFillRGBA`/`pfnDrawLogo`/`pfnDrawCharacter`), `CFontManager` + `UI_DrawString` (BaseMenu-батч) и `Con_Utf*` (батч `Utils.cpp`, dedup — декодер не перепортирован, здесь только форвард).
- `const char*` оригинала → `&str`: интегратору нужен C-строковый слой (NUL-терминация/кодировка движка); сигнатуры `ConsoleStringLen` с out-указателями заменены кортежем.
- Поля `enable_alpha_factor`/`alpha_factor`/`h_console_font` и размер экрана — зеркало глобалок `uiStatic`/`gpGlobals`; интегратор держит их в синхроне (или заменяет на доступ к каноническим структурам при dedup с BaseMenu-батчем).
- Инлайн-обёртки `enginecallback_menu.h` (`PIC_Load`, `PIC_Draw*` и т.д.) в этот порт не входят — отдельный файл.

## DEDUP wave2

Канон: `xash3d-rs/xtypes` (`Point{x:i32,y:i32}`, `Size{w,h}`); зависимость `xtypes = { path = "../../xash3d-rs/xtypes" }` добавлена в `Cargo.toml`. `xtypes` и фасад не тронуты.

- **Заменено (2)**: `Point`, `Size` — локальные `pub struct` + impl с единственным методом `new()` (идентичен каноническому) удалены, заменены на `pub use xtypes::{Point, Size};`.
- **Оставлено локально (0)**: нет; `Rect` в файле не определён.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W3-B134 cargo test`): `test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`).

## REALIZATION (W3-B134)

До: 10 `todo()`-макросов — дефолты трейтов `EngineRenderer` (4), `ConsoleFontBackend` (3), `UtfFuncs` (3); пустые `Todo*`-структуры падали паникой при любом вызове (3 теста это проверяли). После: 0 `todo()` (grep по `src/lib.rs` пуст), публичный API колбэков (`pic_set`/`fill_rgba`/`draw_logo`/`draw_character`/`draw_console_string`/… и pure-хелперы `pack_rgba`/`scale_alpha`/`remaining_size`) без изменений.

- **Дефолты трейтов = no-op/ноль под C-вызывающих**: `EngineRenderer` — пустые тела (C-`pfn*` возвращают `void`); `ConsoleFontBackend::get_font_tall` → 0, `get_text_size` → `(0,0)`, `draw_string` → 0 (ширина нарисованного; `DrawConsoleString`/`ConsoleStringLen`/`ConsoleCharacterHeight` читают их как есть); `UtfFuncs` — C-фолбэки `Utils.cpp`: `process_char` → 0 («нет полного символа/сброс» — протокол, на который ветвятся `UI_DrawString`-циклы), `move_left` → 0 (начальное `k=0`), `move_right` → `pos+1` (хвостовое `return pos+1` оригинала; курсор всегда продвигается).
- **Null-бэкенды** (конкретные, пустые impl поверх дефолтов): `NullEngineRenderer`, `NullConsoleFontBackend`, `NullUtfFuncs` + `NullEngineCallbacks::with_null_backends(w,h)`. Старые имена сохранены как compat-алиасы на Null (`TodoEngineRenderer`/`TodoConsoleFontBackend`/`TodoUtfFuncs`/`TodoEngineCallbacks::with_todo_backends`) — вызовы теперь no-op, не паника.
- **Recording-бэкенды** (конкретные, используются тестами вместо прежних локальных `Fake*`): `RecordingEngineRenderer` (векторы `pic`/`fill`/`logo`/`character`), `RecordingConsoleFontBackend` (настраиваемые `tall`/`text_size`/`draw_ret` + журналы `tall_calls`/`size_calls`/`draws`, конструктор `new(tall,(len,height),draw_ret)`), `RecordingUtfFuncs` (настраиваемые `*_ret` + журнал `calls`).
- **Реальный UTF-бэкенд**: `ConUtfFuncs` — stateful-декодер `Utils.cpp` (`Con_UtfProcessChar`/`Con_UtfMoveLeft`/`Con_UtfMoveRight`, FWGS-ветка: ASCII как есть, 2/3/4-байтные последовательности, срыв на `>=0xF8`, stray continuation → 0, сброс по 0, C-кверки reset/early-return в move-хелперах сохранены), адаптированный к байтам Rust `&str` вместо `char*`: позиции за концом слайса ведут себя как C-NUL (0, не граница символа), а не UB-чтение. Seam для dedup с батчем `Utils.cpp`.
- **Тесты**: прежние 10 поведенческих сохранены (масштаб альфы, подавление логотипа, геометрия/цвет/`QM_TOPLEFT`, форвард UTF — теперь через публичные `Recording*`); 3 panic-теста `Todo*` заменены на `null_backends_are_safe_noops_not_panics` + `trait_defaults_are_noop_zero` + 3 теста `ConUtfFuncs` (декодирование `б`/`€`, границы символов слева/справа по байтам, форвард через `EngineCallbacks`). Итого 15.
- **Проверка**: `CARGO_TARGET_DIR=/tmp/opencode/real-w3b134 cargo test` → `test result: ok. 15 passed; 0 failed` (+ doctest `0 passed`); предупреждений от самого крейта нет (только прежние из `xtypes`).

## MAINUI MENU (2026-12-19, аудит)

Аудит против `EngineCallback.cpp`: REAL вся клей-логика (alpha-scale с
trunc, DrawLogo-подавление, color-static PackRGBA, геометрия
DrawConsoleString, ConUtfFuncs-декодер Utils.cpp) за трейтами
`EngineRenderer`/`ConsoleFontBackend`/`UtfFuncs` (дефолты no-op/0 +
`Null*`/`Recording*` реализации). Заглушек-todo нет (были 10 методов за
трейтами — закрыты Null/Recording). Интегратор линкует:
`pfnPIC_Set/pfnFillRGBA/pfnDrawLogo/pfnDrawCharacter` (W3-B135 `engfuncs`),
`g_FontMgr`+`UI_DrawString` (W2-B046/W3-B127), `Con_Utf*` (W3-B144, dedup —
здесь свой `ConUtfFuncs`).
Тесты: `15 passed; 0 failed; 0 ignored` (baseline, без изменений кода).

