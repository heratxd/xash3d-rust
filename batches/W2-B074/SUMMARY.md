# W2-B074 — FIX PASS

- Пакет: `w2_b074` (C: `engine/server/sv_phys.c`)
- Статус: **PASS** — `cargo test` GREEN: 17 passed, 0 failed, 0 ignored (doc-tests: 0)

## Фикс E0502 (единственная ошибка компиляции из лога)

`src/lib.rs:1320`, `sv_physics_compound`: `ent.ltime = host.cfg().frametime` при живой `&mut host.ents_mut()[id]`.
Минимум: `let frametime = host.cfg().frametime;` до mut-borrow, далее `ent.ltime = frametime;`.

## Вскрытые после компиляции 4 падающих теста (реализация не тронута)

Реализация сверена с C (`xash3d/engine/server/sv_phys.c`, `matrixlib.c`) — верна, ошибочны тесты:

1. `clip_velocity_floor_and_wall` — ожидал `[0,0,0]`; C (`SV_ClipVelocity:508`): `out = in - normal*dot(in,normal)` → `[10,0,0]`.
2. `fly_move_free_and_wall` — оба энтити по дефолту `SOLID_NOT` → 0 touch при ожидаемых 2; задан `solid` обоим (`SOLID_BSP`/`SOLID_BBOX`) per `SV_Impact:258`.
3. `can_pushed_and_can_block` — trigger-ветка (`SV_CanBlock:839`) зануляет bounds, после чего `mins[0]==maxs[0]`; перед BBOX-проверкой bounds восстановлены.
4. `matrix_yaw_roundtrip` — `Matrix4x4_VectorTransform` (`matrixlib.c:261`) прибавляет origin → `[10,1,0]`, а не `[0,1,0]`.

## Проверка

```
cargo test  # в batches/W2-B074/
test result: ok. 17 passed; 0 failed; 0 ignored
```

Изменения только в `batches/W2-B074/` (`src/lib.rs`, этот файл).

## PLAYER PHYSICS (W2-B074 — реализация внутри батча)

Аудит против C (`cl_pmove.c`/`sv_pmove.c`/`sv_phys.c`/`sv_main.c`/`pm_trace.c`):
сама `PM_Move` (Ground/Air/Fly/Friction/Accelerate и т.п.) живёт в game
DLL (`pm_shared`), в репозитории отсутствует как исполняемый C — отсюда
нейтральные no-op дефолты в W1-B040/W1-B049; здесь портированы реальные
`SV_AddGravity`/`SV_Physics_Step`/`SV_FlyMove`/`SV_ClipVelocity` и
cvar-константы.

Новое (аддитивно, `src/lib.rs`, раздел PLAYER STEP):
`PLAYER_GRAVITY=800, PLAYER_FRICTION=4, PLAYER_STOPSPEED=100,
PLAYER_MAXSPEED=320, PLAYER_ACCELERATE=10, PLAYER_AIRACCELERATE=10,
PLAYER_WATERACCELERATE=10, PLAYER_MAXVELOCITY=2000, PLAYER_STEPSIZE=18`
(cvar-дефолты `sv_main.c:935,952-962`; ОТКЛОНЕНИЕ: `PhysConfig.stopspeed`
по умолчанию 75 (старый дефолт порта) != cvar `sv_stopspeed`=100 — в
`player_step` используется 100), `PLAYER_JUMP_VELOCITY=270` (HL SDK
PM_JumpVelocity; в engine C нет),
`PLAYER_HULL1_MINS=[-16,-16,-36]/MAXS=[16,16,36]` и
`PLAYER_HULL3_MINS=[-16,-16,-18]/MAXS=[16,16,18]` (GI
client_mins/maxs, filesystem.c:1372-1377), `PLAYER_VIEW_OFS=[0,0,28]`,
`PLAYER_DUCK_VIEW_OFS=[0,0,12]` (duck eye — deviation: duck-высота
hull3, у HL view_ofs duck = 12),
типы `PlayerStepConfig` (Default = cvar-дефолты, `ent_gravity=1.0`),
`PlayerMoveInput{forwardmove,sidemove,upmove,buttons,viewangles,msec}`,
`PlayerState{origin,velocity,basevelocity,onground,ducked,usehull,view_ofs}`,
`PlayerStepResult{origin,velocity,onground,ducked,view_ofs,usehull}`,
трейт `PlayerHullWorld{player_hull_trace,player_hull_contents}`,
`HullPlane/HullClipNode/BspHullData` (контракт W2-B054),
`BspHullWorld` (порт `PM_RecursiveHullCheck`+`PM_HullPointContents`,
pm_trace.c; offset = `clip_mins - player_mins + origin` как
`PM_HullForBsp`), `FlatHullWorld` (синтетика для тестов),
`pub fn player_step(state:&PlayerState, input:&PlayerMoveInput,
world:&dyn PlayerHullWorld, cfg:&PlayerStepConfig) -> PlayerStepResult`.

Формулы шага: `dt = msec/1000` (NaN/Inf/<=0 -> probe без движения);
gravity `vz -= ent_gravity*g*dt; vz += basevel.z*dt; basevel.z=0`
(SV_AddGravity); clamp +-maxvelocity покомпонентно (SV_CheckVelocity);
ground friction `newspeed = speed - dt*max(speed,stopspeed)*friction`,
масштаб XY (SV_Physics_Step:1586-1600, только если was_onground);
accelerate `add=(wishspeed-vel·dir)`, прирост `min(add, accel*wishspeed*dt)`
по wishdir (forwardmove/sidemove + yaw-basis, pitch игнорируется —
deviation); в воздухе wishspeed капится `min(maxspeed,30)`
(deviation HL PM_AirMove); jump только с земли `vz=jump_velocity`;
moving-ground импульс `vel += (1+dt/2)*basevel` (sv_phys.c:1684);
bump-move до 4 попыток по `player_hull_trace` + `sv_clip_velocity`,
приземление `normal.z>0.7 && vz<g*dt` -> `vz=0`; ground probe трейсом
на `2*DIST_EPSILON` вниз. Origin — центр халла (HL-семантика):
стоя на визуальном полу `floor_z` центр = `floor_z - player_mins.z`
(hull1: +36), глаз = origin+view_ofs.

ОТКЛОНЕНИЯ/стабы: нет water/swim (waterlevel всегда 0), нет step-up
(stepsize только константа), нет лестниц/trigger/touch, нет spectator/
noclipspeed (`upmove` игнорируется кроме duck/jump), нет studio/bbox
physents (только BSP hull1/hull3 world), duck не меняет халл traces
(usehull=3 только в результате), `PhysConfig.stopspeed=75` не тронут.
B054-deviations, найденные на реальном BSP: `CM_HULLMINS[1]=[-16,-16,-18]`
— C hull3, не hull1 (GI hull1 z=-36); `fill_hull` пишет
`lastclipnode = len-1` ДО замены clipnodes (=-1). Интегратор ОБЯЗАН
перебивать clip_mins на GI hull1 и считать lastclipnode=count-1 сам.

Интегратор (W2-B019) за кадр: `PlayerState{origin=center
(спавн-ступни+36 по z), velocity, basevelocity, onground, ducked}` +
`PlayerMoveInput{forwardmove/sidemove из клавиш (±320 clamp),
buttons IN_JUMP=2/IN_DUCK=4, viewangles=yaw камеры, msec=dt*1000}`
-> `player_step(...)` -> `FrameViewState{origin=result.origin,
view_ofs=result.view_ofs, velocity=result.velocity}` в
`w2_b026::compute_frame_view`. dt-источник: `msec` usercmd (хост
режет 50мс-сплит как `cl_run_usercmd`); при отсутствии cmd `msec=16`.

Тесты: +4 unit (`player_step_flat_floor_lands`,
`player_step_horizontal_accel_and_friction`, `player_step_jump_and_wall`,
`bsp_hull_world_flat_floor`) + 1 интеграционный real-BSP
`tests/player_physics_bsp.rs` (awp_lego_2 read-only через
`w2_b054::load_brush_model`; AWP_LEGO_BSP или стандартные пути;
посадка origin.z~36 по clipnode-границе пола). Проверка:
`CARGO_TARGET_DIR=/tmp/opencode/rt-w2b074phys cargo test` —
21 passed unit + 1 passed BSP + 0 doc. Добавлен dep
`w2_b054 = { path = "../W2-B054" }` только для BSP-теста.
