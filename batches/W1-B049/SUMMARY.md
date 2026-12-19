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
