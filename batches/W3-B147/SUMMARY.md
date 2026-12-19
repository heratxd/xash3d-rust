# W3-B147 — BackgroundBitmap.cpp/.h → Rust

Crate: `batches/W3-B147/` (`w3_b147`, edition 2021, zero deps, `src/lib.rs`).
Порт `CMenuBackgroundBitmap` (фон главного меню, наследник `CMenuBitmap`).

## Done (реальная логика/математика, не стабы)

- Конструктор: `szPic=None`, `iFlags=QMF_INACTIVE|QMF_DISABLESCAILING` (бит 2|13, орфография оригинала), `bForceWON=bForceColor=false`.
- `VidInit`: без родителя — размер не трогается; с родителем — `pos=0,0`, размер родителя сырой при `QMF_DISABLESCAILING` у родителя, иначе `Size::Scale()` (trunc по f32 scale uiStatic); `colorBase.SetDefault(0xFF505050)`.
- `Draw` целиком, порядок веток как в C++: root-окно в переходе → `OverrideAlphaFactor` (disable, restore на любом выходе; `ANIM_OUT` — ранний return без рисунка) → `bForceColor` → in-game (`cl_background!=0` — пропуск, `ui_renderworld!=0` — чёрная заливка `0x80000000`) → нет тайлов — `DrawColor` → `szPic` — `UI_DrawPic` белым → тайловый layout.
- Cover-масштабы (`background_scales`): строгое `>` по пропорциям, деление по одной оси с копированием в другую; parallax-ветка `#if 0` не портирована (намертво выключена в оригинале).
- `DrawBackgroundLayout`: `ceil(coord*scale)`/`ceil(size*scale)` в i32, `PIC_Set(255,255,255,255)`, `PIC_Draw(p+d)`.
- `DrawColor`: stroke (`UI_DrawRectangleExt` ширина 1) если `bDrawStroke`, затем `UI_FillRect(colorBase)`.
- Загрузка: `LoadBackgroundImage` — парсер `resource/BackgroundLayout.txt` (`resolution W H`, тайлы `file scaledIgnored x y`, `PIC_Load` с `PIC_NOFLIP_TGA=4`), `CheckBackgroundSplash` (`gfx/shell/splash.bmp`, `media/logo.avi` только при `gamedirOnly`), `LoadBackground` (mod new→WON, base new→WON; no-op если уже загружено; строки логов дословно, включая `succeded`).
- Токенизатор `COM_ParseFile` с нуля по engine/common/common.c: skip whitespace/комментариев `//`, quoted с `\"`, односимвольные `{}()' ,`, слово до whitespace/спецсимвола, EOF в кавычке — частичный токен. `c_atoi`.
- Статики класса — `BackgroundState` (логотип-флаг, размер фона, счётчик, массив 48×`BackgroundImage`).
- 31 unit-тест (записывающий backend): ветки Draw, alpha-restore, ceil на дробном масштабе, успешные/битые загрузки, частичное состояние при ошибке (goto freefile), токенизатор, atoi.

## Stub / dedup

- Трейт `BackgroundBackend` (все методы с no-op default + `NoopBackgroundBackend`): `PIC_Load/Width/Height/Set/Draw`, `FileExists`, `COM_LoadFile`, `UI_FillRect/DrawRectangleExt/DrawPic`, `ClientInGame`, `GetCvarFloat`, uiStatic (alpha enable/factor, scaleX/Y), `ScreenWidth/Height`, `Con_DPrintf`. Реализация — интеграция с движком.
- dedup-типы (локальные минимальные копии, заменить общими при интеграции): `Point`/`Size` (+`scale()`), `CColor` (rgba+init, каналы r/g/b/a), `HImage=u32`, `EAnimation`, `ParentInfo` (срез `m_pParent`), константы цветов `0xFFFFFFFF/0x80000000`, флагов и `PIC_NOFLIP_TGA`.
- `SetInactive`/`ToggleInactive` — пустые, как override в оригинале. `bForceWON` хранится, но в `Draw` этого файла не читается (как в C++).
- База `CMenuBitmap`: портирована только `szPic` (+ `set_picture` только для него); `szFocusPic/szPressPic/eRenderMode*` — вне этого файла, не нужны.

## NEEDS

- Интеграция: `CMenuBaseItem::VidInit` (CalcPosition/CalcSizes) в конце `VidInit` не вызывается — нужен BaseItem-порт.
- Статики общие на все экземпляры в C++; здесь `BackgroundState` внутри экземпляра — при интеграции вынести в глобал фреймворка, иначе несколько контролов загрузят фон по отдельности.
- В C++ запись тайла без проверки `MAX_BACKGROUNDS` (overflow при >48); здесь guard → `false` вместо UB.
- `COM_LoadFile` возвращает `String`: бинарные/не-UTF8 layout-файлы теряют байты (lossy) — для текстового формата приемлемо.
- `PIC_*`/`FileExists` с `gamedirOnly`, cvars и uiStatic — настоящая реализация в движковом backend.

## DEDUP wave2

- Итог: **kept-local: impls**.
- `Point`/`Size` оставлены локально: inherent impl за пределами канона `xtypes` (`ZERO`, `scale()` у обоих типов) — orphan rule не даёт добавить их чужому типу. В `lib.rs` у `Point` оставлена пометка `kept-local: impls`. `Rect` в батче нет.
- В `Cargo.toml` добавлена зависимость `xtypes = { path = "../../xash3d-rs/xtypes" }`.
- Проверка: `CARGO_TARGET_DIR=/tmp/opencode/dedup2b-W3-B147 cargo test` — `31 passed; 0 failed` (+ doc-tests 0).

## DEDUP wave2-retry

Канон: `xash3d-rs/xtypes` (`Point{x:i32,y:i32}`, `Size{w,h}`).

- **Заменено (2)**: `Point`, `Size` — локальные определения удалены, `pub use xtypes::{Point, Size};`. Локальные `ZERO`/`new`/`scale` идентичны каноническим (receiver `scale(self,...)` у канона, тип `Copy` — единственный call-site `parent.size.scale(...)` без изменений).
- **Оставлено локально (0)**: нет.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W3-B147 cargo test`): `test result: ok. 31 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`).

## MAINUI MENU (2026-12-19, аудит)

Аудит против `controls/BackgroundBitmap.cpp/.h`: REAL Draw целиком
(cover-масштабы, layout-парсер, splash-check) за `BackgroundBackend`.
Заглушки: backend no-op дефолтами; `VidInit` в конце НЕ зовёт
`BaseItem::VidInit` (нужен B149 — интегратор допишет вызов).
Интегратор: `BackgroundBackend` поверх B135 (`PIC_Load/Set/Draw`,
`COM_LoadFile`, `ClientInGame`, cvars, uiStatic alpha/scale).
Тесты: `31 passed; 0 failed; 0 ignored` (baseline).


## FULL MENU (2026-12-19)

Аудит против `controls/BackgroundBitmap.cpp/.h`: REAL Draw целиком
(cover-масштабы `background_scales`, layout-парсер `BackgroundLayout.txt`,
splash-check, alpha-restore guard) за трейтом `BackgroundBackend`.
Стаб: только `NoopBackgroundBackend` (дефолты no-op) + dedup-типы
(`Point/Size` мигрированы в xtypes wave2-retry; `CColor/HImage/EAnimation/
ParentInfo` локальные). `VidInit` в конце НЕ зовёт `BaseItem::VidInit`
(NEEDS интегратору с W3-B149 — dedup при слиянии).

Реализовано для запускаемого главного меню: публичный
`RecordingBackgroundBackend` (fill_rects/pic_draws/pic_sets/draw_pics +
настраиваемые screen/in_game/ui_renderworld) — раньше recording-бэкенд
жил только тестовым `Rec` внутри crate. Через него интегратор
(W3-B190/W3-B127) эмиттит фон: без тайлов `DrawColor` fill,
с тайлами+`szPic` — `UI_DrawPic` белым, тайловый layout — `PIC_Set/Draw`.

Тесты: `33 passed; 0 failed; 0 ignored` (baseline 31 + 2 FULL MENU:
`full_recording_background_draw_color`, `full_recording_background_draw_pic_white`).
Doc-tests `0 passed`. Команда:
`CARGO_TARGET_DIR=/tmp/opencode/rt-b147menu2 cargo test`.

Спека для W3-B127: реализовать `BackgroundBackend` поверх `UiBackend`
(`pic_load/pic_set/pic_draw/fill_rgba`→`UI_FillRect`, `draw_pic`→`UI_DrawPic`,
`load_file`→`COM_LoadFile`, `file_exists`, `client_in_game`, `cvar_float`,
`screen_width/height`, uiStatic alpha/scale). Для W2-B019: ничего напрямую
(шлюз — W3-B127 `load_background`).

## REMAINING audit+fix (2026-12-19)

Инвентарь: `grep todo!/unimplemented! src` = 0. Закрыто:
`VidInit → CMenuBaseItem::VidInit` — новый `base_vid_init()`:
`CalcPosition`/`CalcSizes` (BaseItem.cpp:154-220, scale/экран из backend,
отрицательные pos/size от размера родителя или экрана) +
`colorStroke.SetDefault(uiInputFgColor=0xFF555555)` (константа
`UI_INPUT_FG_COLOR`); вызывается в конце `vid_init` после
`colorBase.SetDefault(0xFF505050)`. +2 теста (disable-scaling screen-base,
scaled parent-base). Осталось (интегратор, W3-B149): поля среза нет —
`colorFocus`, `charSize`/`m_scChSize`, `IsAbsolutePositioned()`,
`GetPositionOffset()` (родительское смещение в calc не добавляется);
`BackgroundBackend`-дефолты остаются контрактом движка.
Проверка: `CARGO_TARGET_DIR=/tmp/opencode/rt-b147rem3 cargo test` —
`35 passed; 0 failed; 0 ignored` (+0 doc).
