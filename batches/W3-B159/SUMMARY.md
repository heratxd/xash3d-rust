# W3-B159 — PlayerModelView (mainui/controls)

Порт `PlayerModelView.cpp` (243) + `PlayerModelView.h` (64) → `src/lib.rs`,
пакет `w3_b159`, edition 2021, zero deps. Только файлы в `batches/W3-B159/`.

## API done (реальная логика портирована)

- `PlayerModelView::new()/Default` — конструктор C++: `refdef` нули +
  `fov_x=40`, `ent=None`, `mouseYawControl=false`, prevCursor=0,
  `hPlayerImage=0`, `QM_HIGHLIGHTIFFOCUS`, `PMV_DONTCARE`, `bDrawAsPlayer=true`.
- `calc_fov()` — точная формула: `x = vp[2]/tan(deg2rad(fov_x)*0.5)`,
  `fov_y = rad2deg(atan(vp[3]/x))*2` (f32, как C++).
- `vid_init(env)` — порядок как в C++: `SetDefault` цветов
  (background/stroke/focus; уже выставленные не перезаписываются) →
  `iStrokeWidth==0` ⇒ `uiStatic.outlineWidth` → `base_vid_init` →
  viewport из `m_scPos/m_scSize` → `calc_fov` → `GetPlayerModel` +
  memset-нуление + init ентити: `index=0, body=0, number=1, animtime=time,
  sequence=1, scale=1, frame=0, framerate=1, effects|=EF_FULLBRIGHT,
  controller/prevcontroller=[127;4], origin[0]=45/tan(deg2rad(fov_y/2))
  (в обе origin), origin[2]=2, angles[1]=180 (в оба), player=bDrawAsPlayer`.
- `key_up(key)` — нет ентити ⇒ `true`; `K_MOUSE1` отпускает драг; иначе `false`.
- `key_down(key, env)` — нет ентити ⇒ `true`; `K_MOUSE1` в ректе
  (`UI_CursorInRect`, включительно границы) взводит драг + prevCursor,
  затем fallthrough в base (без звука); `K_LEFTARROW|K_KP_RIGHTARROW` yaw−10,
  `K_RIGHTARROW|K_KP_LEFTARROW` yaw+10 (кейпад в C++ перепутан — сохранено),
  wrap одним шагом ±360 (`wrap_angle_deg`, не modulo);
  `K_ENTER|K_AUX1|K_MOUSE2` ⇒ `sequence++`; handled ⇒ `PlayLocalSound`
  (`uiSoundLaunch`, гейт `QMF_SILENT` через `base.silent`) + `false`;
  прочее ⇒ `base_key_down`.
- `draw(env)` — fill фона; рамка focus-цветом только при
  `HIGHLIGHTIFFOCUS && IsCurrentSelected`, иначе stroke;
  ветка картинки при `(PMV_DONTCARE && ui_showmodels==0.0) || PMV_SHOWIMAGE`:
  `PIC_Set(h,255,255,255,255)`+`PIC_DrawTrans` или строка `"No preview"`
  (`QM_CENTER`, `ETF_SHADOW`, `colorBase`, `m_scChSize`, `font`).
  Иначе модель: `ClearScene`, `refdef.time/frametime` (старый интерфейс),
  alpha: `enableAlphaFactor` ⇒ `kRenderTransTexture`,
  `renderamt=(i32)(alpha*255)` (trunc), иначе `kRenderNormal/255`;
  мышь-драг: `yaw += (cursorX-prevX)/scaleX` с wrap, prevX/prevY обновляются
  всегда в блоке драга (pitch-блок был `#if 0` — не портирован);
  `CL_CreateVisibleEntity(ET_NORMAL, ent)` + `RenderScene(&refdef)`.
- Константы из первоисточников: ключи `keydefs.h` (13/130/131/163/165/207/241/243),
  `EF_FULLBRIGHT=1<<27`, `ET_NORMAL=0`, `kRenderNormal=0/kRenderTransTexture=2`,
  `QM_CENTER=0`, `ETF_SHADOW=2`; `DEG2RAD/RAD2DEG`, `cursor_in_rect`.
- Типы (dedup, только используемые поля): `Color` (CColor: байты b0/g1/r2/a3,
  `set/set_default/is_ok`), `Point`, `Size`, `FocusAnimation`, `OverrideMode`,
  `RefDef`, `EntityState`, `Latched`, `ClEntity`, `UiStaticView` (подмножество
  `uiStatic`), `BaseItemState` (срез `CMenuBaseItem`).
- Тесты (в `lib.rs`): дефолты, `SetDefault`, `CalcFov` (квадрат ⇒ fov_y=fov_x;
  400×300/40° ⇒ ≈30.56), wrap-шаг, cursor-in-rect границы, полный `vid_init`
  (включая перезапись «мусорной» ентити), пресеты, `bDrawAsPlayer=false`,
  ключи без ентити, стрелки+кейпад-квirk, sequence, base-fallthrough, silent,
  mouse-arm/fallthrough, keyup, обе ветки draw, focus/stroke рамка,
  модель/alpha-trunc/showmodel-override, мышь-драг yaw/prev, no-ent draw.

## Stub / trait (реализует интегратор)

Весь рендер/движижок — локальный трейт `PlayerModelViewEnv` (draw-вызовы
НЕ `todo!()`, а методы трейта; в этом крейтe их нет):

- `ui_static()`, `ui_showmodels_value()`, `time()`, `frametime()`
- `default_background_color()` (`uiColorHelp`), `default_stroke_color()`
  (`uiInputFgColor`), `default_focus_color()` (`uiInputTextColor`) — packed rgba
- `get_player_model()` → `Option<ClEntity>` (`EngFuncs::GetPlayerModel`)
- `base_vid_init(&mut BaseItemState)` — дефолт пустой (базовый должен
  посчитать `m_scPos/m_scSize/m_scChSize` из `pos/size/charSize`)
- `base_key_down(key)` — дефолт `false` (= `CMenuBaseItem::KeyDown`)
- `play_local_sound(name)` (`EngFuncs::PlayLocalSound`; silent-гейт уже у нас)
- `fill_rect`, `draw_rectangle_ext`, `pic_set`, `pic_draw_trans`,
  `draw_string`, `clear_scene`, `cl_create_visible_entity`, `render_scene`

## Отклонения от C++ (только null-ентити, где C++ крашится)

- `vid_init`: `GetPlayerModel()==null` ⇒ `ent=None` вместо `memset(NULL)`.
- `draw` модель-ветка без ентити ⇒ возврат после фона/рамки вместо null-deref.
  (`key_up/key_down` null-гард был в C++ — сохранён как есть.)

## NEEDS

- Интеграция `PlayerModelViewEnv`: реальные `UI_FillRect/UI_DrawRectangleExt/
  UI_DrawString`, `PIC_*`, `ClearScene/CL_CreateVisibleEntity/RenderScene`,
  cvar `ui_showmodels`, `gpGlobals->time/frametime`, палитра `uiColor*`,
  `uiStatic` снапшот, базовые `VidInit/KeyDown` от `CMenuBaseItem`.
- Dedup типов: `ClEntity/EntityState/RefDef/Color/Point/Size/BaseItemState/
  UiStaticView` заменить каноническими портами движка/mainui при сборке.
- `NEW_ENGINE_INTERFACE`: в C++ тайминги `refdef` копируются только без него;
  здесь копируются всегда (старый интерфейс). При новом интерфейсе убрать/
  вынести за cfg при интеграции.
- `UI_SOUND_LAUNCH`: взят не-CS16CLIENT вариант `media/launch_select2.wav`;
  CS16CLIENT-сборке нужен `sound/UI/buttonclickrelease.wav` (cfg при интеграции).
- `ent2` и `outline_focus_color` — поля из .h, в .cpp не используются; сохранены
  для паритета (акцессоры `ent2()`).
- Pitch при драге (`#if 0` в C++): не портирован, как в оригинале.

## Проверка

PASS 1: только файлы (Cargo.toml, src/lib.rs, SUMMARY.md). Центральный
`cargo test` — за оркестратором.

## DEDUP wave2

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`; сам `xtypes` не правился).

- **Заменено (2)**: `Point { x, y: i32 }`, `Size { w, h: i32 }` — локальные определения удалены, `pub use xtypes::{Point, Size};` (публичные имена сохранены). Локальных `impl` у `Point`/`Size` не было — только определения; канонический `new` теперь доступен без изменения мест вызова (вызовов `Point::new`/`Size::new` в файле не было, только литералы/поля). Доступы к полям без изменений.
- **Оставлено локально (прочее)**: `Call::Rect(...)` — вариант enum'а записи вызовов, не тип `Rect`; flat-доступов к полю `Rect` нет.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup2-W3-B159 cargo test`): `test result: ok. 25 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`). Baseline до миграции — тот же счётчик 25.

## DEDUP wave2C

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` уже в `Cargo.toml` с wave2; сам `xtypes` не правился).

- **Заменено (0 новых)**: `Point { x, y: i32 }` / `Size { w, h: i32 }` мигрированы в wave2 (`pub use xtypes::{Point, Size};`, локальный `impl new` удалён там же). В wave2C перепроверено: локальных определений `Point`/`Size`/`Rect` и inherent-impl на них в файле нет; вызовов канонных `ZERO`/`scale`/`scale_with`/`add`/`sub`/`AddAssign`/`SubAssign`/`add_vertical`/`add_horizontal`/`is_inside`/`set`/`set_size`/`set_coord` (Point/Size/Rect) в файле нет — менять места вызова не требуется. Rect канона в файле нет: `Call::Rect(Point, Size, Color, i32)` — вариант локального enum'а записи вызовов (тесты), не тип `Rect`; не тронут.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W3-B159 cargo test`): `test result: ok. 25 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`). Baseline (wave2) — тот же счётчик 25.

## FULL MENU (2026-12-19)

Аудит против `controls/PlayerModelView.cpp/.h`: REAL calc_fov, vid_init ентити (origin по fov), key_down/up (drag/yaw wrap/sequence, keypad-quirk), draw (fill/stroke, image-ветка, модель alpha-trunc). Стаб: `PlayerModelViewEnv` трейт (рендер/движижок вне crate).

Изменений нет (аудит-only): главное меню превью модели не содержит (PlayerSetup).

Тесты: `25 passed; 0 failed; 0 ignored` (baseline, `CARGO_TARGET_DIR=/tmp/opencode/rt-b159menu2 cargo test`).

Спека для W3-B127: `PlayerModelViewEnv` на живых EngFuncs (GetPlayerModel/RenderScene/CL_CreateVisibleEntity). Для W2-B019: не нужен.
