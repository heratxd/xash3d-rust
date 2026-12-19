# W2-B026 — cl_view.c → Rust (w2_b026, edition 2021, zero deps)

Источник: `xash3d/engine/client/cl_view.c` (444 строки, 10 функций).
Все 10 функций портированы; `cargo test` — 20 passed.

## Важно про bobbing/punchangle

В `cl_view.c` боббинг НЕ считается, а затухание punchangle отсутствует:
файл только копирует `punchangle/velocity/viewofs` в refdef
(predicted-ветка при `CL_IsPredicted() && !demoplayback`, иначе frame-ветка
с `FL_ONGROUND`). Сам bob/punch/decay живёт в клиентской DLL
(`pfnCalcRefdef`) — здесь это хук `ViewHost::client_calc_refdef`.
Отдельных bob-формул в этом файле нет, выдумывать не стал; тесты
покрывают verbatim-копию punchangle в обеих ветках.

## API done (реальная логика, f32 как в C)

- `ViewCtx::setup_ref_def` — V_SetupRefDef: viewent (scale=waveHeight,
  modelindex/number/index=playernum+1, ET_NORMAL), все скаляры refdef,
  viewport (sb_lines 0/24/48 при viewsize ≥120/≥110/иначе, size=min(vs,100),
  клэмпы высоты, центрирование; целочисленное деление как C),
  `scr_fov=bound(10,·,150)`, FOV calc + widescreen adjust, копии
  predicted/frame (simorg/simvel/viewheight/punchangle/onground/waterlevel).
- `ViewCtx::setup_overview_state` — V_SetupOverviewState: rotated
  (`size[1]<=size[0]`), aspect=max(map,screen) с C-тернарной семантикой,
  `flZoom=(8192/size[rot])/aspect`, zNear=maxs[2], zFar=mins[2],
  origin=VectorAverage.
- `ViewCtx::process_overview_cmds` — V_ProcessOverviewCmds: upmove→zNear,
  JUMP/DUCK→zFar, FORWARD/BACK по оси rotated со знаком zoom<0,
  strafing-ветки rotated/not-rotated, ATTACK/ATTACK2→zoom±0.01,
  guard zoom==0 → 0.0001.
- `ViewCtx::merge_overview_refdef` — V_MergeOverviewRefdef: size_x/y от
  |8192/zoom|, rect xLeft/xRight/xTop/xBottom, vieworg[2]=zFar+zNear,
  mins/maxs с осями rotated/!rotated, viewangles [90,90,0/180/90/-90]
  (таблица rotated×знак zoom), debug-строка при gl_overview==1.
- `ViewCtx::overview_script_text` + `write_overview_script` —
  V_WriteOverviewScript: байт-в-байт формат файла (ZOOM %.2f, ORIGIN/HEIGHT
  с zFar+1, ROTATED %i), запись через `OverviewFs`.
- `ViewCtx::process_show_textures_cmds` — V_ProcessShowTexturesCmds:
  pressed игнорируется, released RIGHT→+1, LEFT→max(1,−1) (оба в одном
  кадре — как в C, left перезаписывает right), static oldbuttons в поле ctx.
- `ViewCtx::calc_ref_def` — V_CalcRefDef: do-while по `nextView`
  (client_calc → merge_overview → render_frame(true) →
  onlyClientDraw=0 после рендера), затем debug-треугольники и dirty-points
  viewport-углов; перед циклом set2d(false)+framecount++.
- `ViewCtx::render_view` — V_RenderView: guards (video_prepped,
  ui_visible&&!renderworld&&!background), ветка setup только при
  frame_valid&&(force||!paused) со сбросом force_refdef, calc безусловно.
- `pre_render` — V_PreRender: initialized/NoFocus(+force_draw_version в
  будущем)/Sleep guards, loading-plaque timeout со сбросом disable_screen,
  begin_frame(!paused).
- `post_render` — V_PostRender: точный порядок всех draw-вызовов;
  draw_2d только для scrshot inactive/normal/snapshot; plaque пропускает
  2D, но screenshot/end_frame всё равно вызываются.
- dedup-хелперы: `bound_f32` (тернарная C-семантика, NaN→high),
  `max_f32_c`, `v_calc_fov`/`v_adjust_fov` (канон — gl_rmath.c; lock_x
  считается в f64 как C double-выражение; bad fov → 90).

## Stub / trait-интерфейсы (реал. реализация при интеграции — TODO)

- `ViewHost` (все draw/render/engine вызовы): по умолчанию no-op;
  `calc_fov`/`adjust_fov` имеют честные default-реализации из gl_rmath.c,
  `model_handle` по умолчанию identity (Mod_Handle — внешний).
  Методы: add_dirty_point, set_ortho_bounds, overview_debug, set_2d_mode,
  inc_framecount, client_calc_refdef (=pfnCalcRefdef, там bob/punch),
  render_frame, draw_debug_triangles, clear_scene, add_entities,
  begin_frame/end_frame, msg_dev_loading_timeout и все post-render
  draw-* по одному методу (tile_clear, hud_active, vgui, touch, rspeeds,
  netspeeds, fps, strobe, pos, ortho_tri, demo_rec, showtex, hud_chlvl,
  console, ui_menu, netgraph, version, debug, s_extra, screenshot).
- `OverviewFs::write_file` — реализация FS_Open/printf внешняя;
  при false — тихий false, как C `if(!f) return`.

## dedup-типы (локальные минимальные копии)

`RefParams` (только поля cl_view.c), `RefOverview`, `UserCmd`,
`PredictedState`, `FrameClient`, константы IN_*/FL_ONGROUND/ET_NORMAL,
`HostState`, `ScrshotAction`, v_calc_fov/v_adjust_fov.

## NEEDS

- Канонические shared-типы из батчей ref_params/const/client.h —
  заменить локальные копии, убрать дубль gl_rmath (calc/adjust fov).
- Реальная реализация `ViewHost` поверх R_/SCR_/CL_/SV_/Con_/UI_/Touch_
  (порядок вызовов и все числовые ветки уже зафиксированы тестами).
- В `RefParams` не хватает `movevars`/`cmd` указателей (в C SetupRefDef
  пишет `refdef.movevars=&clgame.movevars`) — добавить при интеграции.
- `ViewEnt.model` сейчас i32-placeholder (в C — `model_t*` от Mod_Handle);
  `scale` моделирует `clgame.entities->curstate.scale`.
- Полный enum HOST_* (здесь только Frame/NoFocus/Sleep/Other).

## RUNTIME VIEW API

Тонкая per-frame обёртка над существующим `ViewCtx::setup_ref_def`
(`V_SetupRefDef`, cl_view.c:36) — для `RealClientHost` (W2-B019,
sibling wiring pass): `input`/`state` мапятся в `SetupRefDefInput`
(frame-ветка; predicted-ветка при необходимости — полный
`SetupRefDefInput`), делегирование в настоящий `setup_ref_def` с
нейтральным хостом, результат — существующий батчевый `RefParams`.
Не конечные компоненты состояния -> 0, не конечный `fov` -> 90 до clamp;
отрицательные `scr_width`/`scr_height`/`viewsize` -> 0. Runtime-
производные (в C их ставит `pfnCalcRefdef` из клиентской DLL):
`vieworg = origin + view_ofs`, `viewangles = angles + punchangle`.

Точные новые сигнатуры (`src/lib.rs`, раздел RUNTIME VIEW API):

```rust
pub struct FrameViewInput { pub realtime: f64, pub frametime: f64, pub fov: f32, pub scr_width: i32, pub scr_height: i32 }
impl Default for FrameViewInput // realtime 0.0, frametime 0.0, fov 90.0, scr_width 640, scr_height 480
pub struct FrameViewState { pub origin: Vec3, pub angles: Vec3, pub view_ofs: Vec3, pub velocity: Vec3, pub punchangle: Vec3, pub viewsize: i32 }
impl Default for FrameViewState // нули + viewsize 120 (полный экран)
pub fn compute_frame_view(input: &FrameViewInput, state: &FrameViewState) -> RefParams
pub fn compute_frame_view_from_host<H: ViewHost>(input: &FrameViewInput, host: &H) -> RefParams
pub trait ViewHost { /* существующие методы */ fn frame_view_state(&self) -> FrameViewState }
```

`Vec3` — существующий батчевый тип `pub type Vec3 = [f32; 3]` (новый
не вводился). `ViewHost::frame_view_state` — аддитивный метод с
нейтральным дефолтом (`FrameViewState::default()`); существующие
impl'ы в батче не ломаются. `RealClientHost` (W2-B019) переопределяет
`frame_view_state` на свои origin/angles/view_ofs/velocity/punchangle/
viewsize и зовёт `compute_frame_view_from_host(&input, &host)` каждый
кадр; `compute_frame_view` — прямой вариант со state.

Mapping на C (`V_SetupRefDef`, cl_view.c):

- `FrameViewInput.realtime` -> `cl.time` -> `refdef.time` (cl_view.c:56;
  в C `ref_params_t::time` — `float`, здесь вход `f64` под хост-таймер
  W2-B019, в `RefParams` кастится `as f32`); `frametime` ->
  `host.frametime` -> `refdef.frametime` (cl_view.c:57); `fov` -> cvar
  `scr_fov` (`cl.scr_fov`, `bound(10, ·, 150)`, cl_view.c:89,92);
  `scr_width`/`scr_height` -> cvars `scr_width`/`scr_height` (cl_view.c:78-79).
- `FrameViewState.origin` -> `cl.frame.client.origin` (-> `refdef.simorg`,
  cl_view.c:111); `view_ofs` -> `refdef.viewheight` (cl_view.c:112);
  `velocity` -> `refdef.simvel` (cl_view.c:113); `punchangle` ->
  `refdef.punchangle` (cl_view.c:114); `viewsize` -> cvar
  `scr_viewsize->integer` (-> `refdef.viewsize`, viewport по `sb_lines`
  48/24/0 при viewsize <110 / >=110 / >=120 и `size = min(viewsize, 100)`,
  cl_view.c:61,70-87); `angles` — клиентские view angles (в C ставит
  `pfnCalcRefdef`), здесь копируются в `refdef.viewangles` (+ punchangle).
- FOV/viewport считаются существующей логикой `setup_ref_def` 1-в-1
  (включая widescreen `V_AdjustFov` только при `wide_screen` +
  `r_adjust_fov`; в нейтральном wrapper они выключены — дефолты
  `SetupRefDefInput`).

Тесты: до прохода 20 passed; добавлены 2 (`compute_frame_view_defaults`:
дефолты -> viewport [0,0,640,480], fov_y из аспекта 73.7398, origin
конечен; `compute_frame_view_applies_state_and_host`: clamp fov
200->150, viewport при viewsize=100, vieworg/viewangles с punchangle,
путь через `ViewHost::frame_view_state` + нейтральный дефолт трейта).
Итого после: `22 passed; 0 failed` + `0 passed` doc-tests.
Проверка: `CARGO_TARGET_DIR=/tmp/opencode/rt-w2b026 cargo test` — GREEN.

## Тесты (20)

runtime view API defaults/applies+host (см. раздел RUNTIME VIEW API выше);
viewport при viewsize 80/100/110/120; scalar/viewent копии; punchangle
predicted (вкл. onground=-1) и frame-ветки + demoplayback fallback;
fov bound/calc (90°→73.74° при 800×600), bad-fov reset, widescreen
adjust (4:3 no-op, 16:9→106.26°, viewport 800×552→94.77°);
overview setup rotated/not-rotated, cmds (знак zoom, zero-guard),
merge (rect/mins/maxs, таблица углов 4 кейса, debug-строка),
script text байт-в-байт; showtextures edges (press/release/пол 1/оба);
calc_ref_def loop nextView=1,0 с порядком лога; render_view guards;
pre_render guards и timeout; post_render порядок для active+normal,
plaque и snapshot/inactive.

## PLAYER PHYSICS (W2-B026 — аудит, точка интеграции с W2-B074)

Аудит: `cl_view.c` портирован полностью (bob/punch там нет — это
`pfnCalcRefdef` DLL); `compute_frame_view` уже принимает
`FrameViewState{origin,angles,view_ofs,velocity,punchangle,viewsize}`
и кладёт `vieworg=origin+view_ofs`. Шаг игрока реализован в
`w2_b074::player_step` (W2-B074, константы sv_gravity=800 и т.д.) —
здесь только шов.

Интегратор (W2-B019) за кадр: сначала `w2_b074::player_step`
(dt — `PlayerMoveInput.msec` из usercmd; при отсутствии cmd 16),
затем `compute_frame_view(&FrameViewInput{realtime, frametime=dt,
fov, scr_width, scr_height}, &FrameViewState{origin:
result.origin (центр халла), angles: камера, view_ofs:
result.view_ofs (28 стоя / 12 присед), velocity: result.velocity,
punchangle, viewsize})`. ВАЖНО: спавн W2-B019 сейчас ставит
`view_state.origin = entity-origin (ступни, z=64)`, а шаг работает в
centre-семантике (ступни z=64 -> центр 100, глаз 128): при подключении
шага интегратор обязан конвертировать (origin_center = feet + (0,0,36)
для hull1 стоя, +18 присед hull3) — deviation зафиксирована, сам
`compute_frame_view` не тронут.

Стабы остаются: bob/punch-decay (`pfnCalcRefdef`), predicted-ветка
SetupRefDef (только frame-ветка в wrapper). Тесты батча без изменений.
