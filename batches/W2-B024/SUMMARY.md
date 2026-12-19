# W2-B024 — порт `xash3d/engine/client/cl_scrn.c` (746 строк)

Трогали только `batches/W2-B024/`. Крейт: пакет `w2_b024`, edition 2021,
zero deps, `#![forbid(unsafe_code)]`, `src/lib.rs` (1355 строк) + `tests/api.rs`.

Важно про постановку: screenfade и scramble в этом файле **отсутствуют**
(`screenfade_t` живёт в `cl_parse.c`/`cl_game.c`). Здесь перенесено то, что
есть: оверлеи (FPS/pos/net-speeds/r-speeds), скриншоты, levelshot-plaque,
dirty-rect/tile-clear (backtile), credits-шрифт, палитра, текстуры, viewsize,
`SCR_Init/VidInit/Shutdown`. «Fade-тайминг» в файле — только
`disable_screen` у plaque и FPS-тайминг; оба перенесены точно.

## API done (21 C-функция → Rust)

| C | Rust | уровень |
|---|---|---|
| `SCR_DrawFPS` | `FpsCalc::tick` (чистая) + `draw_fps`, `fps_allowed` | REAL: пересчёт framerate раз в сек (`nexttime=max(next+1,last-1)`), spf/fps-строки дословно, min/max/avgrate (`+= (calc-avg)/host.framecount`); гейты (state/showfps/background/scrshot) до тика — статики не трогаются при отказе |
| `SCR_DrawPos` | `format_pos_text`, `vector_length` + `draw_pos` | REAL: `showpos>=2` — вектор `"%.2f %.2f %2.2f"`, иначе длина; позиция `width/2, 4` |
| `SCR_NetSpeeds` | `format_net_speeds` + `net_speeds` | REAL: режимы 1/2 × compress, `Game Time: %02d:%02d` через fmod, ratio `%f`→`{:.6}`; строки с `(width-320, 256)` |
| `SCR_RSpeeds` | `rspeeds` | REAL обёртка: сообщение от хоста, строки с `(width-340, 64)` |
| `SCR_MakeLevelShot` | `make_levelshot` | REAL: только при `request==plaque` → `add_text("levelshot\n")` |
| `SCR_MakeScreenShot` | `plan_screenshot` (чистая) + `make_screenshot` | REAL: вся таблица action→`ShotKind`/cubemap, `envshot_viewsize>0` перекрывает cvar; cleanup после работы; `Inactive` — ранний return **без** очистки (как в C); репорт `Write…`/`Unable to write…`, снапшоты молчат |
| `SCR_DrawPlaque` | `draw_plaque` | REAL: гейт `(allow_levelshots && !changelevel) \|\| background`, stretch на весь экран, `draw_hud(Loading)` только не-background |
| `SCR_BeginLoadingPlaque` | `can_begin_loading_plaque` + `begin_loading_plaque` | REAL порядок C: стоп звука и `audio_prepped=false` всегда → гейты (`disable_screen!=0`, disconnected, key_console) → `update_screen` со старым background → `disable_screen=realtime as f32`, `disable_servercount`, `background=is_background` |
| `SCR_EndLoadingPlaque` | `end_loading_plaque` | REAL: `disable_screen=0` + clear_notify |
| `SCR_AddDirtyPoint` / `SCR_DirtyScreen` | `DirtyRect::add_point`, `dirty_screen` | REAL: min/max-объединение; начальный zero-init статиков C сохранён |
| `SCR_TileClear` | `tile_clear_rects` (чистая) + `tile_clear` | REAL: union текущего+2 старых кадров, ротация `old[1]=old[0]; old[0]=dirty`, сентинел `9999/-9999`, `y2<=y1` — пусто, 4 полосы top/bottom/left/right с пересчётом ширин как в C; `viewsize>=120` — выход без ротации |
| `SCR_UpdateScreen` | `update_screen_route` + `update_screen` | REAL: disconnected→ничего, connecting/connected→plaque, active→render, cinematic→cinematic, прочее→host_error; `pre_render=false` — без post_render |
| `SCR_LoadCreditsFont` | `parse_qfont`, `build_glyph_rects`, `credits_font_path`, `load_credits_font` | REAL: путь `gfx/creditsfont.fnt`, при CRC `0x49eb9f16`/непрочитанном wad — `creditsfont_<con_charset>.fnt` если есть; rect'ы `(word)startoffset %/ width`, `top+rowheight`; парсинг `qfont_t` из байт |
| `SCR_InstallParticlePalette` | `palette_from_image`, `grayscale_palette`, `install_particle_palette` | REAL: `palette.lmp`→`.pal`→`#valve.pal`(768 fakebuffer), страйд 4; fallback grayscale + дословный ворнинг |
| `SCR_RegisterTextures` | `register_textures` | REAL порядок/имена/флаги: `*white`, `*particle`, `*oldparticle`, `paused.lmp`, `lambda.lmp` (+`TF_LUMINANCE` при allow_levelshots), `backtile.lmp` (`UNCOMPRESSED\|NOPICMIP\|NOMIPMAP` без CLAMP), `shellchrome.spr` |
| `SCR_SizeUp_f` / `SCR_SizeDown_f` | `size_up`/`size_down` + `size_up_f`/`size_down_f` | REAL: `min(v+10,120)` / `max(v-10,30)`, запись в cvar `viewsize` |
| `SCR_VidInit` | `vid_init` | REAL порядок: memset draw-state'ов и centerPrint → menu globals size → gamma → VGui → `load_sequence++` → menu/game vidinit → Con_VidInit |
| `SCR_Init` / `SCR_Shutdown` | `init` / `shutdown`, `SCR_CVAR_DEFS` (9), `SCR_COMMAND_DEFS` (5) | REAL последовательность: cvar/команды по спискам (имена/дефолты/archive/help дословно, включая `allow_levelshots`/`v_dark` и опечатку `statistcs`), menu-load fallback (`developer=1`), credits/palette/textures/cinematic/netgraph/vidinit, `-toconsole` ветка; shutdown снимает команды, `creditsFont.valid=false` |

Статики C (`scr_dirty`, `scr_old_dirty[2]`, статики `SCR_DrawFPS`, `scr_init`) —
явные поля `ScreenState`; снимок полей `cls/cl/clgame/menu` — там же
(`state`, `scrshot_*`, `disable_screen`, `background`, `viewport`, `velocity`,
`palette`, `load_sequence`, текстуры, draw-state заглушки).

## Stub / trait (интегратору)

Весь движок вынесен в трейт **`ScrHost`** — 57 методов, все с дефолтом
`todo!()`, интегратор обязан переопределить используемые:

- время/счётчики: `now`, `realtime`, `host_framecount`, `servercount`
- консоль/отрисовка: `draw_string`, `draw_string_len`, `draw_tile_clear`,
  `draw_stretch_pic`, `set_render_normal`, `draw_hud`, `draw_cinematic`,
  `rspeeds_message`, `memprint`, `clear_notify`
- видео: `pre_render`, `render_view`, `post_render`, `host_error`,
  `screenshot`, `cubemap_shot`, `load_texture`, `texture_width`, `load_sprite`
- FS/шрифт/картинки: `crc32_file`, `file_exists`, `cvar_string`, `load_file`,
  `load_image`, `load_internal_image`
- игрок/звук/команды: `local_player`, `stop_all_sounds`, `add_text`
- cvar/жизненный цикл: `msg_dev`, `register_cvar`, `add_command`,
  `remove_command`, `set_cvar_float`, `reset_library_error`, `library_error`,
  `host_state`, `ui_load_progs`, `ui_unload_progs`, `set_active_menu`,
  `developer_level`, `set_developer_level`, `check_parm`, `sys_warn`,
  `init_cinematic`, `init_netgraph`, `rebuild_gamma_table`, `vgui_startup`,
  `menu_globals_present`, `menu_loaded`, `game_loaded`, `menu_vid_init`,
  `game_vid_init`, `con_vid_init`

Локальные типы (все помечены `integrator: dedup`): `Rgba`, `WRect`, `DirtyRect`,
`ConnState`, `ScrShot`, `ShotKind` (VID_*), `HudState`, `KeyDest`, `HostState`,
`MsgLevel`, `Cvars`/`CvarDef`, `CharInfo`/`QfontData`/`CreditsFont`/`ScreenInfo`,
`RegisteredTextures`, `DrawState`/`CenterPrint` (минимальные заглушки под
memset в `SCR_VidInit`), `PlayerPose`, `NetChanStats`, константы `TF_*`
(`TF_IMAGE=6192` и т.д. из `render_api.h`/`gl_local.h`), `NUM_GLYPHS=256`.

## Отклонения

- Указатели `convar_t*` → снимок значений `Cvars` (дефолты: `width=640`,
  `height=480` из `console.c`; `showfps/showpos/net_speeds` — вне файла).
- `calc` в FPS — `f64` вместо C `float` (стат. `framerate` в C и так double;
  расхождение только на экстремальных значениях).
- Короткий буфер палитры (<1022 байт) → grayscale-fallback вместо UB-чтения C.
- `parse_qfont` читает little-endian явно; в C — native cast.
- `Host_Error` в трейте не фатален: после `BadState` всё равно зовётся
  `post_render`, как fallthrough в C после switch (в движке интегратор
  сделает фатальным на своей стороне).
- Построчная отрисовка: `split('\n')` повторяет C-поведение с финальной
  пустой строкой при хвостовом `\n`.

## Тесты: 31, все зелёные (`cargo test`, 0 unit + 31 integration в `tests/api.rs`)

FPS-тайминг (первая секунда→None, кадры до пересчёта, spf, режимы 1/2/3,
min/max/avg, гейты не тикают, X у правого края); sizeup/down clamp;
pos speed/vector и центр; netspeeds все 4 ветки + ratio + таймстемп;
split lines; rspeeds позиция; план скриншотов целиком + viewsize override;
cleanup/inactive-noop/snapshot-silent/cubemap-репорт; dirty-точки и сентинел;
tile-clear геометрия со всех сторон + ротация старых кадров + fullscreen-выход;
plaque-гейты; begin-loading порядок вызовов и все гейты; end-loading;
routing update_screen + bad state; glyph-rects (включая `(word)-1`);
parse_qfont roundtrip/короткий буфер; выбор пути шрифта по CRC; заливка
credits-шрифта и `fontWidth==0`; палитра и fallback; порядок/флаги текстур;
vid_init сбросы и `load_sequence`; levelshot-гейт; init/shutdown цикл,
идемпотентность, menu-load fail → `developer=1`; точность `SCR_CVAR_DEFS`.

## NEEDS

1. Реализовать `ScrHost` на движке (57 методов выше; используемые обёртками —
   все, кроме, возможно, части init-хуков при отдельном жизненном цикле).
2. Слить dedup-типы с общими: `ConnState`/`ScrShot`/`ShotKind`/`HudState`/
   `KeyDest`/`HostState`, `Rgba`, `WRect`, шрифтовые типы, `TF_*`, cvar-слой;
   `DrawState`/`CenterPrint` заменить настоящими `client_draw_t`/
   `gameui_draw_t`/`center_print_t`.
3. Подключить внешние функции, чьи тела в других файлах: `SCR_DrawCinematic`,
   `SCR_InitCinematic` (`cl_scrn` смежники), `SCR_RebuildGammaTable`,
   `CL_InitNetgraph`, обработчики команд `timerefresh`/`skyname`/`viewpos`.
4. Подтвердить источники дефолтов вне файла: `width`/`height` (console.c:
   640/480), `cl_showfps`, `cl_showpos`, `net_speeds` — значения в снимке
   `Cvars` при интеграции читать из живых cvar.
5. Screenfade (`clgame.fade` калькуляция) — отдельным батчем из
   `cl_parse.c`/`cl_game.c`, в этом файле его нет.

## REALIZATION (проход W2-B024, замена стабов)

Счёт verbatim: до — `grep -c 'todo!()' src/lib.rs` = **59** (57 тел дефолтов
`ScrHost` + 2 упоминания в док-комментариях); после — **0** в `src/lib.rs`
и в `tests/api.rs`. Тесты: было 31 passed → стало **37 passed; 0 failed**
(+6 новых на `LocalScrHost`/CRC/memprint), doc-tests 0. Команда:
`CARGO_TARGET_DIR=/tmp/opencode/real-w2b024 cargo test`.

Что сделано:

- Все 57 методов `ScrHost` лишились дефолтных тел и стали обязательными
  (имена/сигнатуры сохранены; интегратор больше не может молча пропустить
  метод). Существующий `Mock` в тестах реализовывал все 57 — тесты не
  менялись (только комментарий).
- Добавлен конкретный [`LocalScrHost`] — программная реализация всего трейта
  на состоянии крейта: поля времени/счётчиков/host_state/developer/ошибки
  библиотеки, реестры cvar (`BTreeMap`, `register_cvar` не затирает
  существующее — как `Cvar_Get`) и команд, args для `check_parm`,
  виртуальная FS+картинки (`add_file`/`add_image`, приоритет над `std::fs`),
  кэш текстур/спрайтов по имени с handle и шириной (`set_texture_width`),
  журнал отрисовки (`drawn_strings`/`tile_clears`/`stretch_pics`/`hud_draws`),
  `shots`, `command_buffer` для `add_text`, счётчики и сообщения.
- Добавлены настоящие свободные функции, которыми пользуется хост:
  `crc32_ieee` (IEEE CRC32 из `crclib.c`, таблица строится из полинома
  `0xEDB88320`), `pretify_mem`/`memprint` (порт `Q_pretifymem`/`Q_memprint`
  из `crtlib.c`: Kb/Mb/bytes, интеграл без дробной части, запятые по C-алгоритму),
  `con_string_len` (алгоритм `Con_DrawStringLen`: max по строкам, сброс на
  `\n`, пропуск color-строк `^x`, ширина из таблицы шрифта).

Per-stub disposition (все 57 методов, каждый ровно в одном списке):

**Real now — 31** (полная логика этого батча, в `LocalScrHost`/свободных функциях):
`now`, `realtime`, `host_framecount`, `servercount` (поля-снимки
`Sys_DoubleTime`/`host.*`/`cl.servercount`); `draw_string_len` (через
`con_string_len`); `rspeeds_message` (хранимое сообщение рендера);
`memprint` (настоящий `pretify_mem`); `load_texture`/`texture_width`/
`load_sprite` (кэш по имени, последовательные handle, реестр ширин —
в GL-интеграторе поверх добавляется только заливка картинки в GL);
`crc32_file` (настоящий CRC по виртуальному/дисковому файлу), `file_exists`,
`cvar_string`, `load_file`, `load_image`, `load_internal_image`
(виртуальная FS → `std::fs`; internal — с обрезкой под fakebuffer);
`local_player` (хранимая поза); `add_text` (дописывание в буфер команд);
`register_cvar`, `add_command`, `remove_command`, `set_cvar_float`,
`reset_library_error`, `library_error`, `host_state`, `developer_level`,
`set_developer_level`, `check_parm`, `menu_globals_present`, `menu_loaded`,
`game_loaded` (реестры/поля/args — та же семантика, что чтение глобалов в C).

**Still-seam — 26** (обязательные методы трейта без тел; в `LocalScrHost`
вызовы честно фиксируются записями/счётчиками/флагами результата, но
настоящий эффект требует GL-контекста/живых DLL, которых в этом крейта нет
и быть не может при zero deps):
`draw_string`, `draw_tile_clear`, `draw_stretch_pic`, `set_render_normal`,
`draw_hud`, `draw_cinematic` (растеризация в текущий GL-контекст);
`clear_notify` (очистка живых notify-строк консоли); `pre_render`,
`render_view`, `post_render` (кадр рендера; `LocalScrHost` только считает
и возвращает настраиваемый `pre_render_ok`); `host_error` (в движке фатален —
фатальность решает интегратор, здесь запись в `host_errors`);
`screenshot`, `cubemap_shot` (захват кадра из framebuffer; здесь запрос в
`shots` + настраиваемый ok); `msg_dev`, `sys_warn` (вывод в живую консоль/
лог); `stop_all_sounds` (живой звуковой миксер); `ui_load_progs`,
`ui_unload_progs`, `set_active_menu` (загрузка UI DLL и живое меню);
`init_cinematic`, `init_netgraph`, `rebuild_gamma_table`, `vgui_startup`,
`menu_vid_init`, `game_vid_init`, `con_vid_init` (тела в соседних файлах
движка: cinematic/netgraph/gamma/VGui и `pfnVidInit` DLL — интегратор).

Breaking change осознанный: частичные реализации `ScrHost` с опорой на
дефолты больше не компилируются — это и есть цель («шов без тел»).
Публичные имена и сигнатуры всех 57 методов сохранены; `Cargo.toml` не
тронут (зависимостей нет, только `std`).
