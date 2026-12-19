# W3-B187 — порт `xash3d/mainui/menus/Gamepad.cpp`

Источник: `/home/heratxd/dev/xash3drust/xash3d/mainui/menus/Gamepad.cpp` (296 строк).
Крейт: `batches/W3-B187/`, пакет `w3_b187`, edition 2021, ZERO deps, один `src/lib.rs` (1438 строк).

## API готово (реальная логика оригинала)

- `EngineAxis` (cpp 32-41) + алиасы `JOY_AXIS_SIDE/FWD/PITCH/YAW/RT/LT/NULL` = 0..6,
  `index()/from_index()/name()/binding_char()`, `ALL`; `AXIS_NAMES[7]` дословно
  (`"Side Movement"` … `"NOT BOUND"`, cpp 43-52).
- Чистые хелперы 1:1 со свитчами файла:
  - `axis_from_binding_char` (`s/f/p/y/r/l` -> оси, иначе Null — cpp 106-133);
  - `binding_char_for_axis_value` (`(int)value`: 0..5 -> `s f p y r l`, иначе `'0'` — cpp 165-175);
  - `q_strncpy_binding` (первые 6 байт cvar-строки в `binding[7]`, паддинг нулями — cpp 82-84);
  - `parse_binding_to_axes` / `axis_binding_string(values)` — туда-обратно;
  - `signed_sensitivity(v, invert)` — буквальное `v *= -1` (cpp 148-161, `-0.0` сохраняется).
- `MenuGamePad` (= `CMenuGamePad`, ctor-имя `"CMenuGamePad"`, cpp 57):
  - `get_config(eng, loc)` (cpp 79-135): `fabs` cvar-ов в слайдеры (кламп слайдера
    применяется), знак `< 0.0` -> инверты, привязки по буквам; порядок
    `ForceDisplayString(L(name))` -> `SetCurrentValue` сохранён (итоговый display
    перезаписывает модель — квирк C++ задокументирован и покрыт тестом);
  - `save_and_pop_menu(eng)` (cpp 142-184): записи `joy_side/joy_forward/joy_pitch/
    joy_yaw/joy_axis_binding` в этом порядке, затем база (`trysaveconfig\n` +
    hide, BaseWindow.cpp 80-84);
  - `init(loc)` = `_Init` (cpp 191-243): баннер, лейбл
    (`QM_CENTER`, `QMF_INACTIVE|QMF_DROPSHADOW`, `uiColorHelp`, «Axis binding map»),
    модель из `AXIS_NAMES`, Setup слайдеров `(0,1,0.1)`/`(0,200,0.1)`, имена/статусы
    дословно (включая опечатку `"Side movement sensitity"`, cpp 211), порядок
    items: background, banner, кнопки Controls/Done, 6 спин-контролов,
    side/invSide/forward/invFwd/pitch/invPitch/yaw/invYaw, лейбл;
  - `vid_init(eng, loc)` = `_VidInit` (cpp 245-275): лейбл `(360,230)`, спины
    `(360, 280+i*50, 256, invSide.size.h)`, `sliderAlign = invSide.size.h -
    side.size.h` (по умолчанию 32-14=18): слайдеры x=630, инверты x=850,
    y=280/330/380/430; `QM_SMALLFONT` везде; в конце `GetConfig`;
  - `show()/hide()/is_shown()` — `UI_GamePad_Menu` (cpp 292-295).
- Свободные функции: `ui_gamepad_precache` (cpp 282-285, `PIC_Load(ART_BANNER)`),
  `ui_gamepad_menu`, константа `MENU_GAMEPAD: MenuEntry` — аналог
  `ADD_MENU(menu_gamepad, …)` (cpp 296).
- Движок — трейты (dedup): `EngineFuncs` (чтение/запись cvar-ов, `pic_load`,
  `client_cmd`) и `Localizer` (`L()`, MenuStrings.cpp:488); есть записывающий
  `RecordingEngineFuncs` и `IdentityLocalizer` — для тестов/интеграции без движка.
- Минимальные контролы (dedup, ctor-дефолты из их .cpp сверены):
  `MenuSlider` (200x14, range 1.0, кламп в `set_current_value`),
  `MenuCheckBox` (32x32, `b_checked`, картинки `cb_*`),
  `MenuSpinControl` (Setup модели: max=rows-1; `set_current_value(float)`
  без клампа + `Display`, `force_display_string` с обрезкой до CS_SIZE-1=63),
  `MenuAction`, `MenuBannerBitmap` (rect 72,72,736,128, `QMF_INACTIVE`,
  BIGFONT, additive), `MenuBackgroundBitmap`-минимум, `CStringArrayModel`,
  `EDefaultBtns` только `Controls=18/Done=19`, `Point/Size/EFontSizes`, флаги
  `QMF_*`, `QM_*`, `uiColorHelp` по умолчанию, `CS_SIZE=64`.
- Тесты в `#[cfg(test)]` (11): enum/имена/кнопки, roundtrip привязок (дефолты,
  усечение, NaN), `Q_strncpy`-обрезка, GetConfig (abs/знаки/кламп, дисплеи
  `lpr0xs`, квирк перезаписи ForceDisplayString), Save (порядок записей,
  `-0.0`, база trysaveconfig), Init (порядок items, Setup, опечатка),
  VidInit (все координаты), precache/MenuEntry/Show, кламп слайдера и
  формат спина без модели.

## Stub (как заглушка, не оригинал)

- `RecordingEngineFuncs` / `IdentityLocalizer` — только учёт вызовов и identity;
  настоящие `EngFuncs`/`L()` при интеграции заменят их.
- `MenuBackgroundBitmap` — пустая оболочка `MenuBaseItem`: ctor (Steam/WON-фон),
  `VidInit`/`Draw`/`LoadBackground` живут в BackgroundBitmap.cpp, сюда не портированы.
- `MenuEntry` — константа вместо статической `CMenuEntry` в глобальном реестре
  (`ADD_MENU`); `show()/hide()` — флаг `shown`, стек окон и `RootChanged` не эмулируются.
- Кнопки — записи `RecordedButton` c колбэком-enum (`ControlsMenu` =
  `UI_Controls_Menu`, `SaveAndPopMenu` = `VoidCb(&CMenuGamePad::SaveAndPopMenu)`);
  настоящего `CEventCallback` нет. Лимит 16 кнопок/`Host_Error` — сторона Framework (B155).
- `MenuSpinControl::set_current_value(&str)` (string-перегрузка, SpinControl.cpp 311-336)
  не портирована — Gamepad.cpp её не использует. Draw/Key/VidInit самих контролов
  не портированы (их файлы), только состояние + Setup/Set/Get/Display-логика.

## NEEDS

- **DEDUP при слиянии:** `EngineAxis` свернуть с каноном B027 (joyinput.c);
  `Point/Size/QMF_*/QM_*/EFontSizes/UI_*_HEIGHT/banner-rect/CS_SIZE/uiColorHelp`
  — с Primitive.h/FontRenderer.h/Bitmap.h/BaseMenu.h (см. B155);
  `EDefaultBtns` — только 2 варианта из 71, заменить полной таблицей B155;
  контролы `MenuSlider/MenuCheckBox/MenuSpinControl/MenuAction/MenuBaseItem/
  MenuBannerBitmap/CStringArrayModel` — с Slider.h/CheckBox.h/SpinControl.h/
  Action.h/BaseItem.h/Bitmap.h/StringArrayModel.h; `EngineFuncs`/`Localizer` —
  с общими портами EngFuncs и `L()` (MenuStrings).
- Подключить настоящий жизненный цикл Framework: `Init` зовёт `_Init` один раз,
  `VidInit` фреймворка выставляет pos/size до `_VidInit` (B155), а также стек
  окон для `Show/Hide/SaveAndPopMenu` и `AddItem -> Item::Init()`. Повторный
  `init()` в C++ дублирует items — поведение сохранено, при интеграции решить явно.
- Реальный `CEventCallback`: кнопки Controls (переход в `UI_Controls_Menu`) и
  Done (`save_and_pop_menu`) должны вызываться, а не записываться в enum.
- Отклонения ради безопасности (задокументированы в коде):
  1) `binding_char_for_axis_value(NaN)` -> `'0'` (в C++ каст NaN в int — UB;
     на x86 даёт INT_MIN -> default `'0'`; Rust `NaN as i32 == 0` дал бы `'s'`);
  2) `CStringArrayModel::get_text(line == count)` -> `""` (в C++ проверка
     `line > count` читает за границей массива — UB; в рабочем диапазоне совпадает);
  3) `Display()` спина: ASSERT диапазона заменён `debug_assert` (release не падает).
- Центральная проверка (PASS 1): файлы только записаны, `cargo test` не запускался.

## DEDUP wave2F

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`; сам `xtypes` не правился).

- **Заменено (2)**: `Point { x, y: i32 }`, `Size { w, h: i32 }` — локальные определения удалены, `pub use xtypes::{Point, Size};` (публичные имена сохранены). Локальный `impl new` у обоих удалён: канонический `new` тождествен по сигнатуре. Доступы к полям `Point.x/y`, `Size.w/h` и литералы без изменений. `Rect` в файле нет.
- **Оставлено локально**: ничего сверх канона — методов на `Point`/`Size` кроме `new` не было; обёртки с собственными `set_coord`/`set_size`/`set_rect` (BaseItem-подобные) не тронуты.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup2f-W3-B187 cargo test`): `test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`). Baseline до миграции — тот же счётчик 11.
