# W3-B158 — PicButton.cpp/h → Rust (PASS 1)

Исходники: `xash3d/mainui/controls/PicButton.cpp` (523) + `PicButton.h` (99).
Крейт: `batches/W3-B158/` (`w3_b158`, edition 2021, zero deps, `src/lib.rs`, ~2110 строк с тестами, 41 тест).

Конфигурация оригинала по умолчанию (`mainui/CMakeLists.txt`): `CS16CLIENT=OFF`,
`MAINUI_RENDER_PICBUTTON_TEXT=OFF`, `TA_ALT_MODE` выключен, `TA_ALT_MODE2=1`
(`PicButton.h:28`). Порт повторяет именно её.

## Done (настоящая логика)

- `PicButton::new()` — все дефолты C++-ctor: `bEnableTransitions=true`,
  `QM_HIGHLIGHTIFFOCUS`, `iFlags=QMF_DROPSHADOW` (присваивание),
  `QM_TOPLEFT`, `SetSize(240,40)`, `m_iLastFocusTime=-512`, `BUTTON_NOFOCUS`.
- `key_down` / `key_up`: Enter/KP-Enter/геймпад-A (13/169/207, `is_enter`) и
  `K_MOUSE1` (241) c гейтами `QMF_MOUSEONLY`/`QMF_HASMOUSEFOCUS`; в `key_up`
  порядок `temp=this → _Event(Released) → PlayLocalSound(uiSoundLaunch)`,
  `QMF_SILENT` глушит звук (логика `BaseItem::PlayLocalSound`).
- `draw_button` + `draw` (pic-ветка): состояние nofocus/focus/pressed
  (pressed выигрывает), фиксация `iFocusStartTime`, статус-текст справа
  (`290*scaleX`, `QMF_NOTIFY`, `uiColorHelp`), фейд-подложка фокуса
  `a=(512-(now-lastFocus))>>1`, пульс `255*(0.5+0.5*sin(now/(75*2)))`
  trunc в int, двойная отрисовка focus+nofocus, серый по `QMF_GRAYED`,
  ранний `return` при вершине стека (после статус-текста, без обновления
  `iOldState` — как в C).
- `draw` (текстовая ветка без картинки, дефолт сборки): `ETF_SHADOW` по
  `QMF_DROPSHADOW` + `ETF_NOSIZELIMIT|ETF_FORCECOL`, grayed → `uiColorDkGrey`
  + ранний return, не-под-курсором → `colorBase` + ранний return, highlight →
  `colorFocus`, pulse → `InterpColor(colorBase,colorFocus,pulsar)`,
  nofocus-анимация → ничего.
- `set_picture_id` (сырой `i32`, проверка `id<0 || id>PC_BUTTONCOUNT` как в C) и
  `set_picture_file` (`PIC_Load` через хост, `button_id` не трогается).
- Переходы: `TransitionContext` = статики C++ (`ButtonStack+depth`, `temp`,
  `transition_state/initial_time`, `s_hCurrentTransPic/Rect/LerpQuads`);
  `push_pbutton_stack` (дедуп верха), `pop_pbutton_stack` (anim перед pop),
  `clear_button_stack`, `get_last_button_text`;
  `set_title_anim` (пуш `temp` ДО проверок `hPic`/`bEnableTransitions`,
  статический rect `{0,buttons_width,26,51}`); `root_changed` (назад —
  двойной `AS_TO_BUTTON`, как в C); `setup_title_quad[_for_last]`
  (float-умножение на scale без усечения + синхрон `s_CurrentLerpQuads[1]`),
  `set_trans_pic[_for_last]`, `get_title_trans_fraction` (кламп только сверху),
  `lerp_quad`, `draw_title_anim` (`TA_ALT_MODE2`: картинка целиком,
  `frac>=1` → сброс пика + `true` раньше `ANIM_OUT`, нет пика → `false`).
- Типы dedup: `HImage`/`HFont` (i32, 0=NULL), `WRect`, `Point`, `Size`,
  `QMF_*`/`ETF_*` биты, `FocusAnimation`, `WindowAnimation`, `MenuEvent`,
  `EDefaultBtns` целиком (72 значения, `PcButtonCount=71==PC_BUTTONCOUNT`),
  `MenuStatics` (кусок `uiStatic` + цвета с дефолтами из `BaseMenu.cpp:68-77`),
  хелперы `unpack_rgb`/`interp_color`.

## Stub (делегировано хосту, дефолты — no-op)

Трейт `PicButtonHost` (11 методов): `pic_set`, `pic_draw_additive_rect`,
`pic_draw_additive`, `pic_load`, `play_local_sound`, `draw_set_text_color`,
`draw_console_string`, `console_char_height`, `draw_string`,
`parent_item_at_cursor_is_self`, `on_event`. Интегратор обязан реализовать
их на живых `EngFuncs::*`/`UI_DrawString`/`_Event`-колбэках.

## NEEDS (интегратору / расхождения с C)

- Отключённые `#ifdef`-ветки не портированы: `CS16CLIENT`-rollover-звук
  (`bRollOver` есть полем, но ветка мёртвая), `MAINUI_RENDER_PICBUTTON_TEXT`
  (experimental, OFF по умолчанию: там `SetPicture` — no-op, текст рисуется
  blur-шрифтом аддитивно, конструктор ставит `QM_LIGHTBLUR`),
  `TA_ALT_MODE` / `ALT_PICBUTTON_FOCUS_ANIM`.
- Фреймворк: `CalcPosition/CalcSizes` заполняют `m_scPos/m_scSize/m_scChSize`
  в C — здесь сеттеры `set_sc_pos/set_sc_size/set_size`; родитель и
  `ItemAtCursor`-идентичность — через хост-bool (в C null-parent там UB).
- Статики → явный `TransitionContext` + индексы кнопок в срезе вызывающего
  вместо указателей: интегратор держит один контекст и стабильный `Vec<PicButton>`
  (реордер/удаление кнопок в стеке ломает индексы; C-указателям было всё равно).
- Два UB в оригинале смягчены (не воспроизведены): `SetPicture(PC_BUTTONCOUNT)`
  читает `buttonsPics[71]` за границей → порт даёт `hPic=0`, но пишет
  `button_id=71` как в C; `PushPButtonStack` переполняет массив на 64 → порт no-op при полном стеке.
- `PIC_Set` в `DrawTitleAnim` в C вызван с 3 каналами — порт передаёт хосту `a=255`.
- Предкеш `buttonsPics` (`UI_LoadBmpButtons`), парсинг цветов из `colors.lst`,
  blur-шрифты — вне этой пары, заполняются интегратором в `MenuStatics` каждый кадр.
- `CMenuBannerBitmap` (friend в C) дёргает `s_*` напрямую — здесь публичные поля
  `TransitionContext` + `*_for_last` делегаты.

## Проверка

PASS 1: только запись файлов, `cargo test` не запускался (центральный прогон
оркестратора). Выполнен только `rustfmt --check` (парсинг/формат). 41 юнит-тест
в `src/lib.rs` покрывает: дефолты ctor, гейты клавиш, silent-звук, границы
`set_picture_id` (включая сентинел), все ветки `draw` (pic/text/pulse/fade/
grayed/pressed/stack-top/status), стек (push/deup/clear/overflow/last-text),
`set_title_anim` (push-before-check, rect 26..51), `root_changed`,
`setup_title_quad[_for_last]`, `draw_title_anim` (done/out/no-pic/lerp вперёд и назад).

## DEDUP wave2

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`; сам `xtypes` не правился).

- **Заменено (2)**: `Point { x, y: i32 }`, `Size { w, h: i32 }` — локальные определения удалены, `pub use xtypes::{Point, Size};` (публичные имена сохранены). Локальный `impl new` у обоих удалён: канонический `new` тождествен по сигнатуре (`const fn` — суперсет). Доступы к полям `Point.x/y`, `Size.w/h` без изменений.
- **Оставлено локально (прочее)**: `WRect { left, right, top, bottom }` (`wrect_t`) — не `Rect` канона (семантика краёв), не мигрирован. Упоминание `Rect` в комментарии и flat-доступов к `Rect` нет.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup2-W3-B158 cargo test`): `test result: ok. 41 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`). Baseline до миграции — тот же счётчик 41.

## DEDUP wave2C

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` уже в `Cargo.toml` с wave2; сам `xtypes` не правился).

- **Заменено (0 новых)**: `Point { x, y: i32 }` / `Size { w, h: i32 }` мигрированы в wave2 (`pub use xtypes::{Point, Size};`, локальный `impl new` удалён там же). В wave2C перепроверено: локальных определений `Point`/`Size`/`Rect` и inherent-impl на них в файле нет; вызовов канонных `ZERO`/`scale`/`scale_with`/`add`/`sub`/`AddAssign`/`SubAssign`/`add_vertical`/`add_horizontal`/`is_inside`/`set`/`set_size`/`set_coord` (Point/Size/Rect) в файле нет — менять места вызова не требуется. Rect канона в файле нет. Оставлен локально `WRect { left, right, top, bottom }` (`wrect_t`) — семантика краёв, не `Rect { pt, sz }`, по правилу волны не мигрируется.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W3-B158 cargo test`): `test result: ok. 41 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`). Baseline (wave2) — тот же счётчик 41.

## FULL MENU (2026-12-19)

Аудит против `controls/PicButton.cpp/.h` (523+99): REAL ключ Enter/mouse гейты, draw pic-ветка (state/fade a=(512-(now-lastFocus))>>1/pulse sin/double focus+nofocus/grayed dkGrey/top-stack early-return) + text-ветка, переходы (stack/title-anim/root_changed/lerp). Стаб: `PicButtonHost` 11 методов с no-op дефолтами (PIC_Load->0 и т.п.), интегратор обязан на EngFuncs.

Изменений нет (аудит-only): W3-B190 draw повторяет pic-ветку подмножеством (без pulse-формулы sin и top-stack guard — guard интеграторский через TransitionContext этого порта); `MainDrawBackend` (W3-B190) — тот же шов, что `PicButtonHost`.

Тесты: `41 passed; 0 failed; 0 ignored` (baseline, `CARGO_TARGET_DIR=/tmp/opencode/rt-b158menu2 cargo test`).

Спека для W3-B127: реализовать `PicButtonHost` поверх `UiBackend` (pic_load/set/draw_additive_rect, draw_string, console_char_height, play_local_sound, parent_item_at_cursor_is_self); статики `TransitionContext` — глобальные при интеграции. Для W2-B019: не нужен.
