# W3-B203 — xash3d/mainui/menus/VideoOptions.cpp (251 строка)

Порт экрана видео-опций (`CMenuVidOptions`) в Rust, standalone:
package `w3_b203`, edition 2021, ноль зависимостей, `src/lib.rs`.
PASS 1: только файлы, `cargo test` не запускался (проверка — оркестратор).

## Сделано (реальная логика, дословно из C)

- Константы `ART_BANNER`/`ART_GAMMA`; `remap_val` (`Utils.h:126`:
  `C + (D - C) * (val - A) / (B - A)`).
- `CMenuVidOptions` (композиция с `CMenuFramework` вместо наследования,
  поля виджетов как в C: `done`, `screen_size`, `gamma_intensity`,
  `glare_reduction`, `fast_sky`, `hi_textures`, `vbo`, `bump`,
  `test_image`, `h_test_image`, `outline_width`):
  - `gamma_update`: слайдер `[0,1]` → `RemapVal(...,1.8,7.0)` →
    `CvarSetValue("gamma")` + `ProcessImage(hTestImage, val)`.
  - `gamma_get`: сырой `gamma` → обратный ремап в слайдер (кламп
    `SetCurrentValue`), `ProcessImage` сырым значением,
    `SetOriginalValue(сырое значение)` — editable хранит сырую gamma,
    как в C (не `[0,1]`).
  - `save_and_pop_menu`: `WriteCvar` в порядке C (screenSize,
    glareReduction, fastSky, hiTextures, vbo, bump; gamma не пишется —
    уже записан), затем база (`trysaveconfig` + hide). Пишутся все
    поля, включая bump/vbo в non-FWGS варианте, как в C.
  - `init` (`_Init`): `hTestImage = PIC_Load(gamma, PIC_KEEP_RGBDATA)`,
    баннер, `testImage` (`iFlags = QMF_INACTIVE` присвоением, rect
    390,225,480,450, картинка gamma), все имена/статусы (`L(..)` — как
    есть)/координаты/Setup/линковки cvar в порядке C; glare — вариант
    FWGS (`r_flaresize`, 100–300/15) или brightness (0–3/0.1); `bump`
    серый при `r_vbo == 0`; `vbo` — `BitMaskCb` на `bump.iFlags`,
    inverted, маска `QMF_GRAYED`; gamma линкется через `GammaGet`
    (`onCvarGet` ⇒ `UpdateEditable` не вызывается, как в Editable.cpp);
    `AddItem` в порядке C (bump/vbo — только при FWGS, testImage последний).
  - `vid_init` (`_VidInit`): `outlineWidth = 2 *= scaleX` с усечением
    int *= float.
  - Диспетчеры колбэков: `press_done` (SaveAndPopMenu),
    `on_screen_size_changed` (SetCvarValue + WriteCvar),
    `on_gamma_changed` (SetCvarValue + GammaUpdate), `toggle_vbo`
    (toggle + BitMaskCb: `(!bInvertMask) == bChecked` ⇒ set else clear
    `QMF_GRAYED` на `bump.iFlags`).
- `CMenuVidPreview::draw`: `viewsize` float→int усечением; `sb_lines`
  (≥120→0, ≥110→24, иначе 48); `size = min(viewsize,100)`; viewport по
  доле `m_scSize`, кламп высоты к `h - sb_lines` и к `h`, выравнивание
  `w &= ~7`, `h &= ~1`, центрирование с вычетом `sb_lines`; белый
  `draw_pic` картинки и красный (`0xFFFF0000`) `draw_rectangle_ext`
  всего rect с `outlineWidth` родителя.
- `ui_vid_options_precache` (загрузка баннера), `ui_vid_options_menu`
  (Show), `global_vid_options()` — dedup-зеркало статика `uiVidOptions`.
- Тесты: 11 (ремап; init FWGS — layout/колбэки/порядок AddItem и
  серость bump; init non-FWGS — brightness-вариант; gamma_get при
  init/клампы; gamma_update и on_gamma_changed; screen_size пишет сразу;
  vbo↔bump битовая маска + прямой BitMaskCb; порядок WriteCvar в save
  без gamma; vid_init-скейлинг outline; viewport-математика превью
  для viewsize 90/100/110/119.9/120; precache+show).

## Stub / dedup (локальные трейты и минимальные типы, помечены `dedup`)

- `EngFuncs` trait: `get_cvar_float`, `cvar_set_value`, `pic_load`,
  `process_image`, `client_cmd`, `is_xash_fwgs`, `scale_x`.
- `UiDraw` trait + `RecordingUi`: только два вызова превью
  (`draw_pic`, `draw_rectangle_ext`); отрисовка остальных виджетов
  фреймворком в файле не переопределена — снимков команд нет, тесты
  проверяют поля виджетов напрямую.
- Минимум виджетов: `MenuBaseItem` (pos/size/sc_pos/sc_size/i_flags/
  имя/статус, SetCoord/SetRect/SetNameAndStatus/SetGrayed),
  `CMenuEditable` (CVAR_VALUE: value/original, без onCvarChange/
  onCvarWrite — в экране их нет), `CMenuSlider` (Setup, кламп
  SetCurrentValue, UpdateEditable сырым чтением), `CMenuCheckBox`
  (toggle, BitMaskCb), `CMenuBitmap`/`CMenuVidPreview`,
  `CMenuPicButton` (только PC_DONE и действие onReleased),
  `CMenuFramework` (background/banner/items/shown/popped,
  SaveAndPopMenu = `trysaveconfig` + hide). Флаги `QMF_*`, `Point`/
  `Size`, `HIMAGE`, `PIC_KEEP_RGBDATA`, `UI_COLOR_WHITE` — dedup-алиасы
  из Primitive.h/BaseMenu/menu_int.h.

## NEEDS

- Интегратору: свести dedup-типы/трейты с каноническими батчами виджетов
  (Editable/Slider/CheckBox/PicButton/Bitmap/Framework/BaseItem) —
  здесь каждый тип минимальный под этот экран; `EDefaultBtns` обрезан
  до одного `Done = 19`.
- `m_scPos`/`m_scSize` превью в C заполняет `CalcPosition`/`CalcSizes`
  фреймворка по `pos`/`size` с масштабом — здесь задаются явно
  (`base.sc_pos`/`sc_size`); при интеграции вызывать настоящий расчёт.
- Ветка `#else` в `_Init` (`PIC_KEEP_SOURCE`) в дереве не определена —
  взят `#ifdef`-вариант `PIC_KEEP_RGBDATA` (`menu_int.h:27`); если
  интегратор соберёт без него, нужен существующий флаг.
- `pExtra = &bump.iFlags` у vbo представлен диспетчером экрана
  (`apply_vbo_bit_mask` пишет прямо в `bump.base.i_flags`); при сведении
  с настоящим `BitMaskCb` вернуть указатель/цель как в C.
- Регистрацию `ADD_MENU(menu_vidoptions, precache, menu)` выполняет
  интегратор в реестре меню (здесь — только `global_vid_options()` и
  свободные функции).
- `KeyDown/KeyUp`-семантика слайдеров/чекбоксов (шаги, звуки, фокус,
  mouse) — вне этого файла (Slider.cpp/CheckBox.cpp): здесь только
  точки диспетча `onChanged` (`apply_current_value`/`toggle` +
  экранный обработчик). Локализация `L(..)` не разрешена — ключи как есть.

## DEDUP wave2F

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`; сам `xtypes` не правился).

- **Заменено (2)**: `Point { x, y: i32 }`, `Size { w, h: i32 }` — локальные определения удалены, `pub use xtypes::{Point, Size};` (публичные имена сохранены). Локальный `impl new` у обоих удалён: канонический `new` тождествен по сигнатуре. Доступы к полям `Point.x/y`, `Size.w/h` без изменений. `Rect` в файле нет.
- **Оставлено локально**: ничего сверх канона — методов на `Point`/`Size` кроме `new` не было; обёртки с собственными `set_coord`/`set_size`/`set_rect` не тронуты.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup2f-W3-B203 cargo test`): `test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`). Baseline до миграции — тот же счётчик 11.
