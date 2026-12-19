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

