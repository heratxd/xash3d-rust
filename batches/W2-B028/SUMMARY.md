# W2-B028 — `engine/client/console.c` → Rust (standalone crate `w2_b028`)

Источник: `xash3d/engine/client/console.c` (2096 строк) + вызываемые из него
`Con_CompleteCommand`/`Con_ClearAutoComplete`/`Cmd_AutoComplete` из
`engine/common/con_utils.c`. Пакет `w2_b028`, edition 2021.
RUNTIME-проход добавил path-deps (только реально вызываемые API):
`w3_b003` (GlBackend/RecordingGl/RealGl), `w3_b138` (MENU_FONT_BMP/glyph UV),
`w3_b169` (BitmapFont/PIC-backend). Соседи W3-B168/B170/B172/B174 проверены
и НЕ подключены: это трейты/менеджер главного меню, консольный путь их не зовёт.
Тронут только `batches/W2-B028/`: `Cargo.toml`, `src/lib.rs`,
`tests/console_tests.rs` (48 тестов), этот файл.

## REALIZATION (W2-B028)

До: 3 исполняемых todo-дефолта трейтов (`FontLoader::load_font`,
`Renderer::draw_character`, `Renderer::draw_background`) + упоминания в доках.
После: **0** todo/unimplemented/panic-макросов в `src/` и `tests/`.
Сигнатуры/API не менялись (85 `pub fn` / 19 `pub struct` / 5 `pub enum` /
5 `pub trait` / 33 `pub const` — как до), все 41 исходных теста сохранены.

- `FontLoader::load_font` (дефолт) → нейтральный `false`, шрифт не трогается:
  `load_conchars` не сохраняет слот, но выбор шрифта по размеру экрана работает.
- `Renderer::draw_character` (дефолт) → no-op, возврат `0`. Геометрия строк
  внутри крата считается по `FontMetrics::char_width` (см. `draw_generic_char`),
  поэтому no-op рендерер не ломает layout; настоящий `R_DrawStretchPic` —
  impl интегратора.
- `Renderer::draw_background` (дефолт) → no-op. `TodoRenderer` сохранён по имени
  (совместимость API), теперь это нейтральный no-op рендерер, а не падающая заглушка.
- Буфер/история/completion/редактирование поля/notify/UTF — уже были реальными
  телами, в этом проходе не переписывались (проверены существующими тестами).
- +3 REALIZATION-теста: голые impl-ы трейтов на дефолтах не падают,
  `load_conchars` с нейтральным загрузчиком, все draw-пути (`draw_solid_console`,
  `draw_input`, `draw_notify`, `draw_progress`, `draw_debug*`) через `TodoRenderer`.

Проверка: `CARGO_TARGET_DIR=/tmp/opencode/real-w2b028b cargo test` —
**44 passed, 0 failed** (41 исходных + 3 REALIZATION), 0 doc-tests, без варнингов.

## RUNTIME (W2-B028): реальный глиф-рендер в GL-контекст хоста

Цель: текст консоли реально рисуется, когда хост даёт GL-контекст и кадр.
Трейты `FontLoader`/`Renderer` и все draw-входы сохранены как были;
добавлены конкретные реализации поверх них (нейтральные дефолты трейтов
и `TodoRenderer` остались для headless/совместимости).

Deps (path, только вызываемые API):
- `w3_b169` — `BitmapFont::create/get_char_abc_widths/get_height/image_width/...`,
  `BitmapFontBackend` (PIC_*), `SYSTEM_FONT_NAME`.
- `w3_b138` — `MENU_FONT_BMP` (32888 байт), `MENU_FONT_WIDTH/HEIGHT=256`,
  `parse_menu_font_bmp_header`, `bmp_pixel_data`, `menu_font_palette_entry`,
  `glyph_rect_normalized` (UV листа).
- `w3_b003` — `GlBackend` trait (`begin/end/tex_coord2f/vertex2f/color4f/
  enable/disable`), `RecordingGl`/`GlCommand` (тесты), `RealGl` (хост),
  константы `GL_QUADS/GL_TEXTURE`.

Реально (не шов):
- [`BitmapMenuFontLoader`] — `FontLoader`: `BitmapFont::create` с
  [`MenuPicBackend`] (pic_load валидирует BMP заголовком W3-B138, возвращает
  handle=1; pic_width/height = 256), ширины `char_widths[256]` из
  `GetCharABCWidths` (advance = tall/2: tall по индексу дефолт [16,24,32]),
  `char_height = GetHeight()`; + декодер листа в RGBA8888
  [`decode_menu_font_rgba`] (BMP 4bpp bottom-up → top-first RGBA, палитра:
  серый пиксель → `(255,255,255,gray)`, чёрный фон прозрачен под glColor).
  Провал (индекс>2, tall<=0, битый BMP) → `false`, шрифт не тронут.
- [`GlConsoleRenderer<G: GlBackend>`] — `Renderer`: каждый символ =
  текстурированный квад `begin(GL_QUADS)` + `color4f` + 4×(tex_coord2f +
  vertex2f) + `end`; UV из `glyph_rect_normalized(ch)` (лист 16x16, v как в
  rect — текстура залита top-first); advance = ширина глифа по метрикам.
  `draw_background` — нетекстурированный квад (disable(GL_TEXTURE) вокруг,
  цвет black?0:16/255, альфа из параметра) — геометрия/альфа настоящие,
  conback-текстура оригинала остаётся швом интегратора.
- [`upload_menu_font_texture`] — прямой GL FFI в стиле W3-B003
  (`#[link(name="GL")]`: glGenTextures/glBindTexture/glTexImage2D/
  glTexParameteri LINEAR+CLAMP_TO_EDGE) грузит RGBA-лист в новую текстуру.
  `GlBackend` W3-B003 бинда текстуры не имеет, поэтому рендерер биндит
  прямым `glBindTexture` только при `with_direct_gl_bind/set_direct_bind`
  (хост гарантирует текущий контекст); по умолчанию бинд — на хосте.

Headless-безопасность: нет GL-контекста/текстуры/валидного шрифта →
`draw_character` без квада (advance по метрикам, 0 при невалидном шрифте),
фон/цвет no-op при не-сконфигурированном рендерере; upload при плохой
геометрии → 0. Паник нет; тесты идут на `RecordingGl` без дисплея.

Проверка: `CARGO_TARGET_DIR=/tmp/opencode/rt-w2b028 cargo test` —
**48 passed, 0 failed** (44 базовых + 4 RUNTIME), 0 doc-tests; свой крейт
без варнингов (варнинги только в соседних deрs: xtypes/w3_b169).

Тесты RUNTIME (+4): метрики bitmap-шрифта ('A'>0, высоты/ширины по индексам,
handle/размеры листа, RGBA декодирован), провалы загрузчика graceful +
`load_conchars`+upload-геометрия, квады `RecordingGl` (1 символ = Begin/End/
4 TexCoord/4 Vertex, UV 'A', строка "Hello" = 5 квадов/60px, фон), headless
safety (невалидный шрифт/нетекстура) + `draw_solid_console` через
GL-рендерер (Begin-число == quads, vislines=240).

## Done (реальная логика, без рендера)

- **Буфер консоли**: кольцевые `text[131072]` ячеек `(color<<8)|byte`,
  `Con_Print`/`Con_Linefeed` (wrap по `linewidth`, `\r`/`\n`, color-string
  `^N` через `is_color_string`/`color_index`), `Con_Clear`.
  Word-wrap в оригинале закомментирован — сохранено как есть.
- **Resize/скролл**: `Con_CheckResize` (reflow снизу вверх с `+con.x`,
  ветка не-инициализированного видео → 80), `Con_PageUp/PageDown/Top/Bottom`,
  `Con_Visible`, `Con_RunConsole` (анимация frac), `draw_console_decision`
  (чистая часть `Con_DrawConsole`, включая connecting/connected-форс).
- **Notify**: `Con_NPrintf`/`Con_NXPrintf`/`UI_NPrintf`/`UI_NXPrintf`
  (готовые строки вместо varargs), `active_notify_lines`,
  `debug_notify_visible`, `Con_ClearNotify`.
- **Поле ввода** (`field_t`): `field_clear`, `field_paste` (через `Clipboard`),
  `field_key_down` (Del/Backspace/стрелки/Home/End/Ins, shift-ins paste),
  `field_char_event` (ctrl-v/c/a/e, overstrike vs insert, кап 255),
  `field_visible_view` (чистая часть `Field_DrawInputLine`).
- **История**: 64 слота, enter-submit с эхом `>...`, Up/Down + ctrl-p/ctrl-n +
  shift-wheel, сохранение in-progress строки при уходе вверх.
- **Key_Console / Key_Message / Con_CharEvent** — чистые функции, эффекты
  возвратом: `KeyOutcome{cbuf, echo, needs_screen_update}`,
  `MessageOutcome{cbuf, log, new_dest}` (вместо `Cbuf_AddText`/`Msg`/
  `SCR_UpdateScreen`/`Key_SetKeyDest` оригинала).
- **Команды**: `set_color_from_args` (`Con_SetColor_f`, argc 1/2/4/usage),
  `default_color`, `message_mode`/`message_mode2`, `toggle_console`
  (решение без UI-вызовов), `close`, список cvar-ов `CON_CVARS` из `Con_Init`.
- **Completion**: `complete_command` один-в-один по `con_utils.c` (single →
  `\cmd `, multi → сортировка + shortest-prefix + printed matches, 2-й
  аргумент через `CommandSource::complete_argument`, argc>=3 — off,
  `@`-префикс скрыт, кап 4096), `auto_complete_string`, `clear_autocomplete`.
- **UTF**: stateful `UtfDecoder::force` (CP1251-таблица из 64, CP1252, `?`),
  `utf_move_left/right`, `apply_font_settings_changed` (charset→codepage/utf8).
- **Draw-логика без пикселей**: `draw_generic_char`, `draw_generic_string`
  (color, hideChar), `draw_string_len`, `field_draw_input_line`,
  `draw_input`, `draw_progress`, `draw_notify`, `draw_debug(_lines)`,
  `draw_solid_console` — вся геометрия/циклы настоящие, рисование — `Renderer`.
- **Шрифты (выбор)**: `set_font`/`restore_font`/`invalidate_fonts`,
  `select_font_size` (логика `Con_LoadConchars`), `load_conchars` через трейт.

Сохранённые кваки оригинала (покрыты тестами): история перезаписывает слот
`next%64` пустой in-progress строкой при первом Up и упирается на `history==6`
после 64 слотов; Ctrl-C в поле чистит его; Ctrl-E даёт отрицательный scroll;
`Field_KeyDownEvent` RightArrow передаёт `widthInChars` вместо длины;
`utf_move_left` без utf8 при pos=0 возвращает -1; `Con_DrawStringLen`
пропускает символ после `\n`; multi-completion ставит курсор **до**
`ConcatRemaining`; `Con_ClearAutoComplete` не чистит `shortestMatch`.

## Stub (трейт) — superseded REALIZATION-проходом выше

- `Renderer::draw_character` / `Renderer::draw_background` — больше не падающие
  дефолты: нейтральные no-op/`0` (см. REALIZATION). `TodoRenderer` — no-op
  рендерер; свой рендерер легко подставить (в тестах — `CountingRenderer`).
- `FontLoader::load_font` — нейтральный дефолт `false`: `Con_LoadConsoleFont`
  (GL-текстура + парсинг `qfont_t` из fonts.wad) — impl интегратора движка.
- Не портированы как отдельные функции: `Con_VidInit` (загрузка
  conback/loading-текстур), `Con_DrawVersion` (есть только
  `format_build_string`), `Con_DrawCharacter`/`Con_DrawString`/
  `Con_DrawCharacterLen` (сложены в `draw_generic_char`/`draw_generic_string`
  и `FontMetrics::{char_width,char_height}`).
- Регистрация cvar/command в `Con_Init` (`Cvar_Get`/`Cmd_AddCommand`) —
  только константный список `CON_CVARS`; `init()` не трогает реестр движка.

## NEEDS (для интегратора)

- **dedup**: локальные типы/константы, помеченные `dedup:` в коде —
  `Rgba` (rgba_t), `RectF` (rectf_t), `KeyDest`, `ClientState` (cls.state),
  `KeyMods`, `Field` (field_t), `ConsoleFont` (cl_font_t), `ConNPrint`,
  `NotifyEntry` (notify_t), `MAX_STRING`, `QCHAR_WIDTH`, коды клавиш K_*,
  `COLOR_TABLE_DEFAULT`/`g_color_table`. При сборке движка — одна общая копия.
- **Трейты окружения**: `Renderer` (реальный GL-рендер), `FontLoader`
  (парсинг qfont), `Clipboard` (системный буфер обмена),
  `CommandSource` (реестр команд/cvars + 2-аргументное дополнение).
  Через `CommandSource` движок также применяет submit-выходы `KeyOutcome`:
  `cbuf` в командный буфер, `echo` в `Msg`, `needs_screen_update` →
  `SCR_UpdateScreen`; `ToggleOutcome` — в `Key_SetKeyDest`/`UI_SetActiveMenu`.
- **Упрощения vs оригинал** (осознанные): токенизатор completion —
  только пробелы+двойные кавычки (без `;`, escapes, спец-токенов движка —
  нужен общий `Cmd_TokenizeString`); `print` принимает `realtime` и флаг
  `dedicated` параметрами вместо `host.realtime`/`Host_IsDedicated()`;
  фаза мигания курсора — параметр `blink_off` вместо `(realtime*4)&1`;
  чат-позиция в `draw_notify` упрощена (без `pfnChatInputPosition`);
  `draw_solid_console` последовательность y/rows повторяет C-цикл 1:1 —
  визуально сверить с реальным Renderer-ом при интеграции.
- `Con_DrawConsole` при connecting + `developer<4` в оригинале может
  нарисовать и notify, и solid за один кадр; порт возвращает один `DrawOutcome`
  (приоритет solid, notify — только если `display_frac==0`) — сверить
  при интеграции с настоящим `Con_DrawConsole`.
- Безопасность вместо UB: индексы за пределами буфера в resize-reflow
  пропускаются; `linewidth<=0` игнорируется (в C — деление на ноль);
  completion-строки режутся на 255 байт (в C — `Q_sprintf` без капа).

## Tests

`cargo test`: **48 passed, 0 failed** (41 исходных + 3 REALIZATION + 4 RUNTIME,
0 doc-tests; `CARGO_TARGET_DIR=/tmp/opencode/rt-w2b028`).
Покрыто: buffer append/wrap/`\r`/цвета/clear, string-length, page/top/bottom,
resize-reflow (в т.ч. video-not-init), история (submit/nav/partial/wrap-64
с кваком/ctrl-p-n/shift-wheel), enter-ветки (active/disconnected-prepend/
slash), ctrl-L, paging-ключи, поле ввода (insert/bs/del/arrows/home/end/
ctrl-a/e/v/c, overstrike, paste, кап 255, видимое окно), UTF CP1251 +
multibyte backspace, completion (single/multi/no-match/empty/`@`/2-й арг/
3-й арг-off/case/backslash/`Cmd_AutoComplete`/через K_TAB), con_color
(все argc-ветки+clamp), message-mode+Key_Message, toggle-решения,
notify (границы/expire/цвет/окно), run_console/close, draw-decision ветки,
выбор шрифта/charset, generic-string/len через CountingRenderer.
REALIZATION (+3): нейтральные дефолты `Renderer`/`FontLoader` не падают,
`load_conchars` с нейтральным загрузчиком, draw-пути через `TodoRenderer`.
RUNTIME (+4): bitmap-метрики/декод, graceful провалы, GL-квады на
RecordingGl, headless + solid-console через GL-рендерер (см. RUNTIME выше).

## API counts

До RUNTIME: `pub fn` — 85, `pub struct` — 19, `pub enum` — 5,
`pub trait` — 5, `pub const` — 33, тестов — 44.
После RUNTIME: `pub fn` — 102, `pub struct` — 22, `pub enum` — 5,
`pub trait` — 5, `pub const` — 39, тестов — 48.
Добавлено: `BitmapMenuFontLoader`, `MenuPicBackend`, `GlConsoleRenderer`
(+ `decode_menu_font_rgba`, `upload_menu_font_texture`, 6 GL-констант);
существующие сигнатуры не менялись.
