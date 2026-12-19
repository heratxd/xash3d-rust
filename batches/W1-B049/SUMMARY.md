# W1-B049 — порт `sv_pmove.c` (1251 строка C) в Rust

Крейт `w1_b049`, edition 2021, **ноль зависимостей**. `src/lib.rs` (2148 строк) + `tests/pmove.rs` (22 теста, все зелёные, предупреждений 0).

## Что сделано реально (движок sv_pmove)

Все 32 функции оригинала портированы как методы `SvPmove<W,H>` / свободные хелперы:

- `SV_ClearPhysEnts`, `SV_ConvertPMTrace` (48-байтовая семантика: поля до plane + hitgroup + ent; `deltavelocity` в `trace_t` нет), `SV_ClipPMoveToEntity` (нет кастомного свипа → `allsolid=false`)
- `SV_CopyEdictToPhysEnt` — все ветки SOLID_NOT/BSP/BBOX/CUSTOM/default, player/bot naming, studio hitbox, `takedamage` float→int trunc, трункация имени как Q_strncpy
- `SV_AddLinksToPmove` / `SV_AddLaddersToPmove` — рекурсия по area-дереву (индексы вместо линков), фильтры groupinfo/groupop, owner/trigger skip до visents, monsterclip, corpse_solid, null-size, bounds ±256 в setup, true-origin/minmax для клиентов
- Callback-обёртки `pfn*`: Particle (NULL-guard + байты zvel/life), TestPlayerPosition, StuckTouch (дедуп по ent, кап MAX_PHYSENTS), PointContents (currents→WATER), TruePoint/HullPointContents, PlayerTrace/Ex, TraceLine/Ex (save/restore usehull, выбор physents/visents, **static-cache при неизвестном флаге**), HullForBsp, **TraceModel — реальная матричная математика** (CreateFromEntity все ветки roll/pitch/yaw, ITransform, TransformPositivePlane), TraceTexture/Surface (ground bounds check), PlaySound (exclude=local_weapons), PlaybackEventFull (FEV_NOTHOST на dedicated)
- `SV_InitClientMove` (hulls, dll get_hull_bounds, PM_Init), `PM_CheckMovingGround` (momentum `(1+ft/2)*basevelocity`, сброс FL_BASEVELOCITY), `SV_SetupPMove`/`SV_FinishPMove` (все поля, onground→FL_ONGROUND+groundentity, angles pitch/3, SetMinMaxSize, runfuncs=false)
- Unlag целиком: `SV_ShouldUnlagForPlayer`, `GetTrueOrigin/MinMax`, `FindEntInPack` (кольцевой walk), `UnlagCheckTeleport` (>128), `SetupMoveInterpolant` (latency clamp 1.5, sv_maxunlag clamp+сброс cvar при <0, lerp_msec clamp 0.1/≥updaterate, finalpush, скан backup-фреймов, nointerp на dead/EF_NOINTERP/teleport, lerpFrac bound 0..1), `RestoreMoveInterpolant` (включая квирк: первый вызов при `has_update=false` только взводит флаг)
- `SV_RunCmd` (+`run_cmd_area` с явным деревом): deferred при `next_movetime>realtime`, **разбиение msec>50 на две половины, второй impulse=0**, CmdStart→PreThink→RunThink→Setup→PM_Move→Finish→Link→touch-цикл (players_only break, velocity=deltavelocity на время Impact, restore после)→PostThink/CmdEnd→RestoreInterpolant

## Трейты (нейтральные no-hit дефолты, без паник)

- `PmoveWorld` (11): model_info→`None`, true/hull_point_contents→`CONTENTS_EMPTY`, player_trace_ext→`PmTrace{fraction:1.0, endpos:end, inopen:true, ent:-1}` (no-hit), test_player_position→`(-1, no-hit PmTrace у pos)` (свободно), hull_for_bsp→`(0, pe.origin)` (точечный hull), recursive_hull_check→no-hit `Trace{fraction:1.0,endpos:end}`, trace_texture/trace_surface→`None`, get_model_type→`0`, get_model_bounds→нулевой бокс. Это `pm_trace.c`/`pm_surface.c`/BSP, не этот файл; реальный мир переопределяет. `clip_pmove_to_entity` по умолчанию `None` (как отсутствие physFuncs).
- `PmoveHost` (19): pm_init, pm_move, cmd_start/end, pre/post/run_think, update_base_velocity, link_edict, impact, set_min_max_size, start_sound_ex, playback_event_full, refresh_userinfo, particle (BF-сеть), cvar_set_float, setup_hulls — все no-op (`setup_hulls` не трогает массивы). Гейты: `allow_lag_compensation→false`, `is_dedicated→false`, `sv_update_player_base_velocity→false`, `get_hull_bounds→None`, `dev_error→eprintln!`.

## Типы (dedup, помечены в коде)

`Vec3`, `EntVars` (progdefs.h, только читаемые поля), `Edict{vars, classname_str, owner/groundentity как индексы}`, `PhysEnt`, `PmTrace`, `Trace`, `UserCmd`, `PlayerMove` (массивы по C-размерам 600/64), `Client/ClientFrame/EntityState/Interp`, `AreaNode`, `ModelInfo{kind,flags}`, константы из const.h/pm_defs.h/world.h/netchan.h (MAX_PHYSENTS=600, SOLID_*, FL_*, CONTENTS_*, backup 128/16).

## Тесты (22, фейковый мир+хост + нейтральные дефолты)

CopyEdict ветки, AddLinks фильтры (trigger/monsterclip), ladders, setup/finish roundtrip (origin 0.1, onground, angles −10/45/5), moving-ground momentum (101.0), TraceLine cache+usehull restore, TraceModel rotated/unrotated, unlag setup→50 (середина) и restore, restore-quirk, RunCmd split msec=100→2×50 + impulse 204 refresh + touch velocity restore, deferred cmd, sound exclude, event FEV_NOTHOST, init hulls, find_ent wrap.

## NEEDS (интеграция с движком)

1. Реализации `PmoveWorld` из `pm_trace.c`/`pm_surface.c`/`sv_world.c` (BSP-трейсы, hulls) и `PmoveHost` из game DLL (`pfnPM_Move` — сама физика игрока в DLL, не в этом файле) + `SV_LinkEdict`/`SV_Impact`/`SV_SetMinMaxSize`/`SV_UpdateBaseVelocity`/`SV_PlayerRunThink`. До интеграции работают нейтральные no-hit/no-op дефолты трейтов (см. REALIZATION ниже).
2. `pfnParticle`: BF_WriteCoord — битовая упаковка координат (net_buffer.c), хост должен писать сам; здесь только guard и байты zvel/life.
3. Реальное area-дерево `sv_areanodes` адаптировать в `AreaNode` (индексы edict вместо линкованных списков); `run_cmd` без дерева использует пустой лист.
4. `string_t` classname: в движке резолвится из пула строк в `classname_str` при линковке.
5. W32 ABI-варианты pfnPlayerTrace_w32 (DLL_LOADER/MSVC sret) не портированы — в Rust не нужны.

## REALIZATION

- Было: 30 дефолтов трейтов `PmoveWorld`/`PmoveHost` падали при вызове без переопределения; чистая математика sv_pmove уже была реальной и не тронута.
- Стало: все 30 заменены нейтральными no-hit/no-op дефолтами за теми же локальными трейтами — трейсы `fraction=1.0/endpos=end/ent=-1`, contents `EMPTY`, `test_player_position=-1` (свободно), hull→`(0, origin)`, модель/текстура/поверхность→`None`, колбэки хоста→no-op, гейты lag/dedicated→`false`. API и все старые тесты сохранены; маркеров stub/паник в `src/` не осталось.
- Добавлены 3 теста: `trait_defaults_no_hit`, `host_defaults_noop`, `sv_pmove_with_noop_world_and_host` (пустой мир+хост: init, trace, test-position, contents, trace-model — без паник и без попаданий). Итого 22 теста.
- Проверка: `CARGO_TARGET_DIR=/tmp/opencode/real-w1b049 cargo test` — GREEN (22 passed, 0 warnings), `cargo fmt` применён.

## PLAYER PHYSICS (W1-B049 — аудит, реализация в W2-B074)

Аудит: `sv_pmove.c` портирован как glue (setup/finish, physents,
unlag, RunCmd-сплит), но `PmoveHost::pm_move` по умолчанию no-op —
сама `PM_Move` живёт в game DLL. Реальный шаг — `w2_b074::player_step`
(gravity 800, friction 4, stopspeed 100 (cvar), maxspeed 320,
accelerate/airacceleate 10, maxvelocity 2000 — `sv_main.c`).

Интегратор (W2-B019): серверный вариант шага идентичен клиентскому —
`PlayerMoveInput` из `UserCmd` (forwardmove/sidemove/upmove/buttons/
viewangles/msec), `PlayerState{origin=центр халла,velocity,
basevelocity,onground,ducked,usehull,view_ofs}`, вызов
`w2_b074::player_step` с `BspHullWorld` по hull1; результат ->
`ClientData/EntityState` (origin/velocity/onground->FL_ONGROUND/
groundentity, view_ofs) и в `w2_b026::FrameViewState`. dt — msec cmd
(сплит >50 — `SV_RunCmd`/`cl_run_usercmd`).

Стабы остаются: `PmoveHost::pm_move/pm_init` (DLL pm_shared),
water/swim, step-up, лестницы, studio/bbox physents. Тесты батча без
изменений: 22 passed.

## PM RUN (W1-B049 — реальный `pm_move` в батче)

**Аудит трейтов против C.** В `sv_pmove.c` DLL-шаг — ровно один вызов
между setup/finish (`svgame.dllFuncs.pfnPM_Move(pmove, true)` в
`SV_RunCmd`, sv_pmove.c:1211; в репозитории это vtable-слот 34
`pfn_pm_move` в W2-B069, а `pfnRunPlayerMove` там stub 104->0 — ABI-шов
интегратора, здесь не тронут). Поэтому из `PmoveHost` физике нужен
только `pm_move` (+`pm_init` в `SV_InitClientMove`); остальные методы
(cmd_start/end, thinks, link/impact, sound/event, minmax, unlag-гейты,
hulls) — движковые сервисы `SV_RunCmd`, не шаг. Из `PmoveWorld` шагу
нужен hull-трейс: в C это колбэки `playermove_t` из pm_defs.h
(`PM_PlayerTrace[Ex]`, `PM_TestPlayerPosition[Ex]`, `PM_TraceLine[Ex]`,
`PM_PointContents/PM_TruePointContents`, `PM_HullPointContents`,
`PM_HullForBsp`, `PM_TraceModel`, `PM_TraceTexture/Surface`,
`PM_GetModelType/Bounds`, `PM_Particle`, `PM_PlaySound`,
`PM_PlaybackEventFull`, `PM_StuckTouch` — в батче свободная
`stuck_touch`). Наша локальная реализация использует только
`player_trace_ext` (через новый шов `PmHullTrace`, бланкетно для любого
`PmoveWorld`); остальное — для полной DLL-parity (вода/studio/step).

**Реализовано** (локальная адаптация `w2_b074::player_step`, без dep
на w2_b074; типы — этого батча, `Vec3=[f32;3]`):

- Константы `PLAYER_GRAVITY=800, PLAYER_FRICTION=4,
  PLAYER_STOPSPEED=100, PLAYER_MAXSPEED=320, PLAYER_ACCELERATE=10,
  PLAYER_AIRACCELERATE=10, PLAYER_MAXVELOCITY=2000,
  PLAYER_JUMP_VELOCITY=270, IN_JUMP=2, IN_DUCK=4`, hull1/view_ofs,
  `PM_DIST_EPSILON`; `PmStepConfig` (Default=cvar-дефолты sv_main.c).
- `pub fn pm_move_step(pm: &mut PlayerMove, world: &dyn PmHullTrace,
  cfg: &PmStepConfig)` — порядок как в W2-B074: dt (`pm.frametime>0`,
  иначе `cmd.msec/1000`) -> gravity (`vz-=ent_gravity*g*dt;
  vz+=basevel.z*dt`, basevel.z сброс) -> clamp +-maxvelocity ->
  ground friction (только was_onground) -> accelerate (yaw-basis из
  `cmd.viewangles`, воздух cap `min(maxspeed,30)`) -> jump только с
  земли (`vz=270`) -> moving-ground импульс `(1+dt/2)*basevel` ->
  bump-move до 4 по `world.pm_hull_trace` с `pm_clip_velocity`
  (приземление `normal.z>0.7 && vz<g*dt && descent -> vz=0`) ->
  ground probe на `2*DIST_EPSILON`. Пишет обратно: origin/velocity/
  basevelocity(z-folded при dt>0), `view_ofs` 28/12,
  `usehull` 0 стоя/1 присед (индексы этого батча, не HL 1/3),
  `b_in_duck`, `oldbuttons=cmd.buttons` (dt>0), флаги
  FL_DUCKING/FL_ONGROUND, `onground` = индекс physent земли (0=мир
  после setup) или -1 — что `finish_pmove` превращает в
  FL_ONGROUND/groundentity. Эффективный конфиг: `pm.gravity>0` ->
  ent_gravity, `pm.friction>0` -> friction, `pm.maxspeed>0` ->
  maxspeed (кламп положительным `clientmaxspeed`).
- `FlatPmWorld{floor_z,wall_x,player_mins}` — синтетический плоский
  пол через `PmoveWorld::player_trace_ext` (центр встаёт на
  `floor_z - player_mins.z`; пол 0/hull1 -> 36) + contents; аналог
  `FlatHullWorld` из W2-B074.
- Хосты с реальным телом: `PlayerStepHost{world:FlatPmWorld,cfg}`
  (`pm_move` -> `pm_move_step` по своему плоскому миру) и
  `WorldStepHost<W:PmoveWorld>{world,cfg}` (по хранимому миру).
- Шов для движка: новый метод трейта
  `pm_move_with_world(&mut self, pm, server, &dyn PmHullTrace)`
  (дефолт делегирует в `pm_move`); `run_cmd_area` теперь зовёт его,
  передавая `&self.world` — FakeHost-stand-ins в тестах не сломаны.
  Голый дефолт `PmoveHost::pm_move` остаётся identity: в его
  сигнатуре нет мира, реальное тело дают хосты выше либо
  переопределение `pm_move_with_world`.
- Фикс setup: `setup_pmove` теперь ставит `pm.frametime =
  msec*0.001` (в C `SV_SetupPMove` ставит только `globals->frametime`;
  клиентский `CL_SetupPMove` ставит pmove->frametime).

**Интегратор:** `SvPmove::new(real_world, WorldStepHost::new(
real_world_clone), n)` или хост с переопределённым
`pm_move_with_world`, зовущим `pm_move_step(pm, world, &cfg)`;
`PmoveWorld::player_trace_ext` реального мира — BSP-трейс (как
`PM_PlayerTraceExt`). Дальше цепочка та же: `SV_RunCmd`-аналог
(`run_cmd_area`: CmdStart->...->Setup->pm_move->Finish->link->touch)
уже был собран до этого шага.

**Остаток/deviations:** нет water/swim (waterlevel не трогается), нет
step-up/лестниц, нет clip по studio/bbox physents (только hull-трейс
мира), pitch в базисе игнорируется, `dead`/`spectator`/`movetype` и
флаг `server` шагом игнорируются, шаг не зовёт звуковых/ивентных
колбэков DLL и не заполняет `touchindex` (`stuck_touch` есть свободной
функцией батча для мира, который строит трейсыtouch-а).

**Тесты** (baseline 22 passed -> +3 новых, synthetic flat floor):
`pm_run_forward_gravity_lands_flat_floor` (forwardmove с высоты:
гравитация садит на центр z=36, onground=0/FL_ONGROUND, дальше
accelerate до <=320 и трение гасит скорость в покое),
`pm_run_jump_from_ground_flat_floor` (vz>200 и origin.z>36 только с
земли; в воздухе кнопка не переустанавливает vz; приземление обратно),
`sv_run_cmd_flat_floor_forward_and_land` (полный путь run_cmd_area:
origin.x растёт, z=36, FL_ONGROUND, groundentity=Some(0)).
Проверка: `CARGO_TARGET_DIR=/tmp/opencode/rt-w1b049pm cargo test` —
**25 passed, 0 failed** (doc 0; предупреждений своего крейта 0),
`cargo fmt` применён. Предыдущий раздел "PLAYER PHYSICS" про
identity-стаб `pm_move` настоящим superseded.
