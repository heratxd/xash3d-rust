# W3-B177 — Audio.cpp → Rust (PASS 1, файлы только)

Источник: `xash3d/mainui/menus/Audio.cpp` (217 строк).
Крейт: `batches/W3-B177/`, package `w3_b177`, edition 2021, **zero deps**, `src/lib.rs`.

## API done — методы CMenuAudio, все реальные (6/6 + 2 free-функции)

- `CMenuAudio::new()` — `CMenuFramework("CMenuAudio")`, 9 контролов дефолтными ctor своих классов, `old_vibrate = 0.0` (статический `uiAudio` в C++ ноль-инициализирован).
- `init()` / `_init()` — `CMenuItemsHolder::Init`-гард (один раз) + дословный `_Init`: баннер `ART_BANNER="gfx/shell/head_audio"`; слайдеры `volume`/`MP3Volume`/`suitvolume` (`0..1`, шаг `0.05`, y=280/340/400), вибрация (`0..5`, шаг `0.05`, (700,570), `onChanged=VibrateChanged`); спин `s_lerping` с моделью `["Disabled","Balance","Quality"]`, шрифт `QM_SMALLFONT`, rect `(320,470,300,32)`; чекбоксы `dsp_off` (320,520), `snd_mute_losefocus` (320,570), `s_reverse_channels` (320,620); `vibration_enable` (700,470) с `iMask=QMF_GRAYED|QMF_INACTIVE`, `bInvertMask=true`, `onChanged=BitMaskCb` (цель — `vibration.iFlags`); кнопка Done (`PC_DONE`, (72,230), `SaveAndPopMenu`). Порядок `items` = порядок `AddItem` в C: background, banner, Done, sound, music, suit, lerping, noDSP, muteFocusLost, reverseChannels, vibrationEnable, vibration.
- `get_config(eng)` — `LinkCvar` всех 9 в порядке C (`volume`, `MP3Volume`, `suitvolume`, `vibration_length`, `s_lerping` как `CVAR_VALUE`, `dsp_off`, `snd_mute_losefocus`, `vibration_enable`, `s_reverse_channels`); если `!vibrationEnable.bChecked` — `vibration.SetGrayed(true)` (как в C, снятия здесь нет — это делает BitMaskCb); `old_vibrate = vibration.GetCurrentValue()`.
- `vid_init(eng)` — `_VidInit` = только `GetConfig()`.
- `vibrate_changed(eng)` — при `old != new`: `ClientCmd(FALSE, "vibrate %f")` → `vibration.WriteCvar()` → `old = new` (порядок C; `%f` = `{:.6}`).
- `vibration_enable_changed()` — диспатч `CMenuCheckBox::BitMaskCb` на `vibration.iFlags` (при `invert=true`: checked снимает GRAYED|INACTIVE, unchecked ставит).
- `save_and_pop_menu(eng, host)` — запись всех 9 cvar в порядке C (sound, music, suit, vibration, lerping, noDSP, muteFocusLost, vibrationEnable, reverseChannels), затем `host.base_save_and_pop_menu` (`ClientCmd(FALSE,"trysaveconfig\n")` + `hide`).
- `show(eng, host)` — `Init` → `VidInit` → `reload` → `host.framework_show()` (поток `CMenuBaseWindow::Show`).
- `ui_audio_precache(eng)` — `PIC_Load(ART_BANNER)`; `ui_audio_menu(audio, eng, host)` — `uiAudio.Show()`. Константы: `ART_BANNER`, `LERPING_STRINGS`, `PC_DONE=19`, `MENU_AUDIO_NAME="menu_audio"`.
- `reload(eng)` — шаг `Reload` из Show: каждый editable перечитывает cvar при изменении (порядок AddItem).
- 10 юнит-тестов в `lib.rs` (по заданию PASS 1 не гонялись — центральный cargo test оркестратора).

## Stub / dedup (зависимости локально, помечены `dedup` в коде)

- Трейты: `AudioEngine` (`get_cvar_float`/`cvar_set_value`/`client_cmd(false,…)`/`pic_load`, дефолтные `get_cvar_string`/`cvar_set_string` для общего CVAR_STRING-пути) + записывающий `RecordingEngine`; `FrameworkHost` (`hide`/`framework_show` + default `base_save_and_pop_menu` с `trysaveconfig\n`). Реальный `CMenuFramework::Show/Hide/SaveAndPopMenu`, стек окон, переходы — у хоста.
- Типы: `Point`/`Size`, `QMF_GRAYED/QMF_INACTIVE/QMF_DROPSHADOW`, `EFontSizes/HFont`, `PC_DONE` — Primitive.h/FontRenderer.h/BtnsBMPTable.h. `MenuBaseItem` (только name/status/pos/size/i_flags/font + SetName/SetCoord/SetSize/SetRect/SetGrayed) — BaseItem.h. `MenuEditable` (LinkCvar force-update, UpdateCvar→haveUpdate, WriteCvar по типу, без onCvarGet/onCvarWrite/bUpdateImmediately) — Editable.{h,cpp}. `CMenuSlider` (ctor size 200x14/DROPSHADOW/range=1, Setup, кламп SetCurrentValue тернарником Slider.h, NaN проходит), `CMenuCheckBox` (ctor 32x32/DROPSHADOW, `!!GetCvarFloat`, `BitMaskCb` дословно), `CMenuSpinControl` (ctor min0/max1/range0.1, Setup(model): max=rows-1/range=1, GetCurrentString) — controls/Slider|CheckBox|SpinControl. `CStringArrayModel` (ptr-ctor, GetRows/GetText) — model/StringArrayModel.h. `CMenuBannerBitmap` (только picture), `CMenuBackgroundBitmap` (пустой маркер), `DoneButton` (запись AddButton: (72,230+n*50)) — controls/Bitmap|BackgroundBitmap|Framework.cpp.
- Упрощения именно dedup-части (не Audio): `WriteCvar` контролов перед записью синхронизирует editable-значение из UI-поля (`cur_value`/`b_checked`) — в реальном потоке это делают `SetCvarValue` контролов перед `QM_CHANGED`. `CStringArrayModel::get_text` безопасен на границах (`line>=count → ""`), в C++ проверка `line > count` пропускает `line==count` за границу массива. `LerpingCvarWrite()` в Audio.cpp только объявлена (строка 45) и нигде в репозитории не определена — порт не выдумывает тело.

## NEEDS (для сведений в общий крейт)

- Реальные `EngFuncs::GetCvarFloat/CvarSetValue/CvarSetString/ClientCmd/PIC_Load`, настоящий `CMenuFramework`/`CMenuBaseWindow` (Show: RootChanged, стек, курсор, переходы; Hide; SaveAndPopMenu), наследование контролов от общих `CMenuEditable`/`CMenuBaseItem` с реальными `VidInit/Key/Draw/UpdateEditable` и колбэками (`WriteCvarCb`/`BitMaskCb`/`VoidCb`), `L()`-локализация строк меню, `QM_SMALLFONT`-хэндл (в C++ `font = fs+1` при SetCharSize, а Audio пишет enum напрямую — сверить при dedup шрифтов), статический `uiAudio` + регистрация `ADD_MENU(menu_audio, UI_Audio_Precache, UI_Audio_Menu)`, настоящий `CStringArrayModel` (решить OOB-проверку), мёртвая декларация `LerpingCvarWrite` — подтвердить, что тела нет ни в одной сборке.

## DEDUP wave2E

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`; `xtypes` не правился).

- **Заменено (2)**: `Point { x, y: i32 }`, `Size { w, h: i32 }` (Primitive.h) — локальные определения и `impl new` (const fn) удалены, `pub use xtypes::{Point, Size};` (публичные имена сохранены). Канонический `new` тождествен по сигнатуре. Доступы к полям без изменений.
- **Rect**: в файле отсутствует — мигрировать нечего. **KEPT локально: ничего** (beyond-canon impls/полей у Point/Size нет).
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup2e-W3-B177 cargo test`): `test result: ok. 10 passed; 0 failed; 0 ignored` (+ doctests `0 passed`). Baseline до миграции — тот же счётчик 10.
