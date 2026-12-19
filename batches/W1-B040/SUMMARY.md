# W1-B040 — cl_pmove.c → Rust

Источник: `xash3d/engine/client/cl_pmove.c` (1382 строки) + `pm_shared/pm_defs.h`,
`common/{usercmd,pmtrace,entity_state,const}.h`, `engine/common/{world,matrixlib}.c` (только хелперы).
Крейт: `batches/W1-B040/`, пакет `w1_b040`, edition 2021, **0 зависимостей**.
Объём: `src/lib.rs` 1873 строки, `tests/tests.rs` 672 строки, **24 теста, все зелёные** (`cargo test`).
Все локальные зеркала движковых типов помечены `integrator: dedup`:
`Vec3` (`vec3_t`), `PhysEnt`, `PlayerMove` (`playermove_t`, списки — `Vec`, `num*` = `len`), `PmTrace`/`PmPlane`,
`UserCmd`, `EntityState`, `ClientData`, `LocalState`, `ClEntity`, `ModelInfo`/`HullHandle`/`MsurfaceHandle`,
`MoveVars`, `WeaponData`, `RunCmd` (`runcmd_t`), `PredictedState` (`cl_predicted_data_t`), `Particle`, `Mat4`.

## Реализовано по-настоящему (52 pub fn, f32, константы как в C)

- Счётчики: `cl_clear_phys_ents`, `PmovePushState::push/pop` + `cl_push_pm_states`/`cl_pop_pm_states` (warn-ветки C → `false`).
- `cl_set_up_player_prediction` — тело в C целиком `#if 0`, честный no-op.
- `cl_clip_pmove_to_entity(None, …)` → `tr.allsolid=false` (ветка «DLL-функции нет»); `Some(engine)` → трей.
- `cl_copy_entity_to_phys_ent(ent, model: Option<&ModelInfo>) -> Option<PhysEnt>` — весь switch по `solid`
  (NOT/BSP: модель+пустые mins/maxs; BBOX: studio-hitbox; CUSTOM: brush/studio по типу; default), имя обрезается до 31 символа (`Q_strncpy[32]`), `takedamage = player!=0 ? DAMAGE_AIM : DAMAGE_YES`, `blending` — первые 2 байта.
- `add_links_admits` + `cl_add_links_to_pmove(pmove, entity_numbers, get_entity, model_of, playernum, maxclients)`:
  фильтры (world/`SOLID_TRIGGER`/owner==`playernum+1`/player/нулевой hull/`SOLID_NOT`+`skin==CONTENTS_NONE|modelindex==0`)
  и бакеты vis (`<MAX_PHYSENTS=600`) / phys (`<600-maxclients`, solid BSP|BBOX|SLIDEBOX|CUSTOM) / move (`<MAX_MOVEENTS=64`, SOLID_NOT+skin≠NONE).
- `cl_set_solid_players(...)` — гейт `cl_solid_players`, пропуск: себя, не-игрока, `messagenum!=parsecount`, `MOVETYPE_NONE`, `EF_NODRAW` (state), `!solid` (state).
- `rank_for_contents` (порт из `world.c`), `cl_true_point_contents`, `cl_water_entity` (→`-1`/None- вход), `cl_get_water_entity` (`<=0`→None),
  `pfn_point_contents` (current `-14..=-9` → `CONTENTS_WATER`, raw в `*truecontents`), `pfn_true_point_contents`.
  Цикл moveents: только `SOLID_NOT`+brush, `usehull=2` на время `hull_for_bsp` с восстановлением.
- Матрицы (чистый порт `matrixlib.c`, scale=1): `matrix_from_entity` (ветки ROLL/PITCH/YAW/identity, `TAU/360`),
  `matrix_vector_i_transform`, `matrix_transform_positive_plane` — используются в true-contents/water/trace-model вместо трейной заглушки.
- Трейс-обёртки (логика/usehull-восстановление настоящие, сам трейс — трей, см. ниже): `cl_trace_line`,
  `pfn_{test_player_position,test_player_position_ex,player_trace,player_trace_ex,trace_line,trace_line_ex,hull_point_contents,hull_for_bsp,trace_model,trace_texture,trace_surface}`,
  `pfn_play_sound` (гейт `runfuncs`), `pfn_playback_event_full` (гейт существования энтити `clientindex+1`).
  `pfn_trace_model`: трансформ start/end (матрица для повёрнутого BSP, иначе `−offset`), `trace.ent=None`,
  обратная трансформация плоскости, `endpos=VectorLerp(start,fraction,end)`; texture/surface — bounds-check `0<=ground<numphysent`.
- `pfn_particle(alloc, origin, color, life, zpos, zvel)` + `apply_static_particle`: `die+=life`, `ptype=PT_STATIC`, `vel=(0,0,(zpos*zvel) as f32)` (i32-продукт, wrapping), None-origin отклоняется до аллокации.
- `pfn_stuck_touch`: дедуп по `ent`, лимит `MAX_PHYSENTS`, `deltavelocity=pmove.velocity`, `tr.ent=hitent`.
- `cl_init_client_move(engine, pmove, mins, maxs, movevars) -> Vec<String>`: `server=false`, `runfuncs=false`, `movevars`,
  `setup_hulls`, перечисление `MAX_MAP_HULLS=4` через `get_hull_bounds` (лог-строки `CL: hull{i}, …` — формат float отличается от `%g`),
  копирование hulls в `pmove`, `player_move_init`. Присваивания колбэков в C здесь — реализация трейта.
- `cl_set_solid_entities(pmove, initialized, world, world_model, active, frame_valid, add_links)`: ранний выход без инициализации, мир первым в phys+vis, add-links только при active+valid.
- `pm_check_moving_ground(cd, state, frametime)`: при отсутствии `FL_BASEVELOCITY` — `vel += (1+frametime*0.5)*basevelocity`, очистка basevelocity; флаг всегда сбрасывается.
- `cl_setup_pmove` / `cl_finish_pmove` — поле-в-поле как в C (вкл. `time*1000`, `frametime=msec/1000`, `dead=health<=0`, `spectator!=0`, двойное присваивание `flSwimTime` свёрнуто, int↔float касты duck/swim/waterjump, `physinfo` zero-pad до 256).
- `cl_run_usercmd`: сплит `msec>50` пополам (та же рекурсия/порядок, итеративно на owned-клонах), setup → `player_move(pmove,false)` → finish → `lastground` (индекс→`physents[i].info` при `0<i<numphysent`) → `post_run_cmd` → `time+=msec/1000`.
- `cl_fake_usercmd`: тот же сплит, только `post_run_cmd`. `cl_post_run_cmd`: from/to из frame-состояния, `runfuncs=true`, `t=cl_time`.
- `cl_check_prediction_error(...) -> (PredictionError, Option<String>)`: `frame=ack & CL_UPDATE_MASK(127)`; `len>64` → Teleport (error cleared, origin не тронут); иначе origin в слоте = серверный, `error=delta`, при `len>0.25 && maxclients>1` — `correction_time=smoothtime`, при `showerror && len>0.5` — строка `"prediction error on {parsecount}: {len}\n"`. `maxspd` считается и не используется, как в C.
- Чистые хелперы ветки prediction: `calc_prediction_t` (t0==t1→0, иначе bound 0..1), `interpolate_predicted` (snap при `>128` по любой оси; view_ofs лерпится только при равном usehull; waterlevel/viewmodel/usehull всегда из `to`),
  `update_predicted_onground` (2D-дельта ground-ентити → moving=1+correction=0; z-дельта отключена, как в C), `apply_correction_smoothing` (возвращает эффективный smoothtime: `<=0` внутри ветки → `0.1`).
- `run_prediction_loop(engine, pmove, lastground, predict, commands, ack, outgoing, parsecountmod, start_time, predicted_origins, params) -> Option<(from_slot,to_slot)>`:
  цикл из обеих веток `CL_PredictMovement` (`frame=1..`, break при `frame>=127` / `current>=outgoing`), `runfuncs=!processedfuncs`, пометка processed, запись `predicted_origins[cmd_mod]`.

## Заглушки (todo!() — нужны движок/DLL, 15 шт.)

Трейт `PmoveEngine` (14 методов, дефолты — `todo!()`, кроме отмеченных):
`clip_move_to_entity`, `player_trace_ext`, `test_player_position`, `hull_point_contents`, `hull_for_bsp`,
`world_point_contents`, `recursive_hull_check`, `trace_texture`, `trace_surface`, `play_sound`,
`playback_event_full`, `player_move` (DLL `pfnPlayerMove`), `post_run_cmd` (DLL `pfnPostRunCmd`), `player_move_init` (DLL `pfnPlayerMoveInit`).
No-op дефолты (не todo): `pmove_init` (`Pmove_Init`), `setup_hulls` (`Mod_SetupHulls`), `get_hull_bounds → None` (`pfnGetHullBounds` вернул false).
Отдельно: `cl_predict_movement(_engine)` — `todo!()` (нужны глобалы cls/cl/netchan/refdef/host; собирать из `run_prediction_loop` + хелперов выше).

## NEEDS (интегратору, сигнатуры из трейта)

```rust
pub trait PmoveEngine {
    fn clip_move_to_entity(&self, pe:&PhysEnt, start:Vec3, mins:Vec3, maxs:Vec3, end:Vec3, tr:&mut PmTrace); // DLL pfnClipMoveToEntity; None-ветку даёт cl_clip_pmove_to_entity
    fn player_trace_ext(&self, pmove:&PlayerMove, start:Vec3, end:Vec3, flags:i32, ents:&[PhysEnt], ignore_pe:i32, filter:Option<&dyn Fn(&PhysEnt)->bool>) -> PmTrace; // PM_PlayerTraceExt
    fn test_player_position(&self, pmove:&PlayerMove, pos:Vec3, ptrace:&mut PmTrace, filter:Option<&dyn Fn(&PhysEnt)->bool>) -> i32; // PM_TestPlayerPosition
    fn hull_point_contents(&self, hull:&HullHandle, num:i32, p:Vec3) -> i32;   // PM_HullPointContents
    fn hull_for_bsp(&self, pe:&PhysEnt, pmove:&PlayerMove) -> (HullHandle, Vec3); // PM_HullForBsp
    fn world_point_contents(&self, p:Vec3) -> i32;                              // world hulls[0], node 0
    fn recursive_hull_check(&self, hull:&HullHandle, num:i32, plane_node:i32, plane_side:i32, start:Vec3, end:Vec3, trace:&mut TraceResult); // SV_RecursiveHullCheck
    fn trace_texture(&self, pe:&PhysEnt, vstart:Vec3, vend:Vec3) -> Option<String>;      // PM_TraceTexture
    fn trace_surface(&self, pe:&PhysEnt, vstart:Vec3, vend:Vec3) -> Option<MsurfaceHandle>; // PM_TraceSurface (struct msurface_s*)
    fn play_sound(&self, pmove:&PlayerMove, channel:i32, sample:&str, volume:f32, attenuation:f32, flags:i32, pitch:i32); // внутри: S_RegisterSound+S_StartSound(player_index+1,…)
    fn playback_event_full(&self, flags:i32, clientindex:i32, ent:&ClEntity, eventindex:u16, delay:f32, origin:Vec3, angles:Vec3, fparam1:f32, fparam2:f32, iparam1:i32, iparam2:i32, bparam1:i32, bparam2:i32); // CL_PlaybackEvent
    fn player_move(&self, pmove:&mut PlayerMove, server:bool);                  // DLL pfnPlayerMove
    fn post_run_cmd(&self, from:&LocalState, to:&mut LocalState, cmd:&UserCmd, runfuncs:bool, time:f64, random_seed:u32); // DLL pfnPostRunCmd
    fn player_move_init(&self, pmove:&mut PlayerMove);                           // DLL pfnPlayerMoveInit
    fn pmove_init(&self, pmove:&mut PlayerMove) {}                               // Pmove_Init
    fn setup_hulls(&self, mins:&mut [Vec3;4], maxs:&mut [Vec3;4]) {}            // Mod_SetupHulls
    fn get_hull_bounds(&self, i:i32) -> Option<(Vec3,Vec3)> { None }             // DLL pfnGetHullBounds (Some = true)
}
```

Глобалы C → параметры: `clgame.pmove`→`&mut PlayerMove`; `cl.maxclients`/`clgame.movevars.maxspeed`→`SetupParams{maxclients,maxspeed}`;
`cl.playernum`→`playernum`; `cls.netchan.{incoming_acknowledged,outgoing_sequence}`→`ack/outgoing_command`;
`cl.predict[128]`/`cl.commands[128]`/`cl.predicted.origins[128]`→срезы в `run_prediction_loop`;
`cl.predicted.*`→`PredictedState`; `Mod_Handle(modelindex)`→замыкание `model_of`; `CL_GetEntityByIndex`→замыкание `get_entity`;
`CL_AllocParticle`→замыкание `alloc` в `pfn_particle`; `cl_solid_players->integer`→`bool`; `cl_showerror/cl_smoothtime/cl_nosmooth`
→параметры `cl_check_prediction_error`/`apply_correction_smoothing`. w32-ABI варианты (`pfnPlayerTrace_w32` и т.п.) не портированы — DLL-лоадер принадлежит интегратору.

## Отклонения от C (осознанные)

1. `pfn_trace_line{,_ex}` при flags ∉ {`PM_TRACELINE_PHYSENTSONLY`,`PM_TRACELINE_ANYVISIBLE`}: C возвращает статический (устаревающий) `pmtrace_t`, Rust — `PmTrace::default()`. Возврат везде по значению, не указатель на статик.
2. `cl_set_solid_players`: C пишет `physents[numphysent]` без проверки (резерв гарантируют вызывающие); Rust пропускает при полной таблице.
3. `cl_set_solid_entities`: при провале копии мира C всё равно считает 1 слот; Rust считает 0. `PmovePushState::pop` — `Vec::truncate` вместо восстановления счётчиков при живом массиве.
4. В `cl_predict_movement` после цикла указатели `from==to` (нулевая интерполяционная дельта) — баг оригинала сохранён семантически в хелперах; `run_prediction_loop` дополнительно возвращает предпоследний слот, чтобы интегратор мог выбрать не-багнутое поведение явно.
5. `cl_trace_line` клонирует срез physents перед вызовом трейта (заимствование); на поведение не влияет.
6. Лог `cl_init_client_move`: `{}` вместо `%g`.

## Тесты (24, детерминированные, мок-трейт в tests/tests.rs)

rank_for_contents; clear+push/pop; матрица yaw90 (i-transform + positive-plane); copy_entity по всем solid + no-model;
add_links (все фильтры + 3 бакета); set_solid_players (все фильтры + cvar off); true-contents ранжирование + water + disabled-moveent;
point_contents current→water; get_water_entity guard `<=0`; trace_line usehull=2/восстановление/диспетчер phys-vs-vis/неизвестный flags;
clip без DLL; particle (die/vel/None) + stuck_touch дедуп; moving-ground импульс и флаг; setup/finish roundtrip (duck/water/usetime касты, physinfo, dead);
run_usercmd сплит 100мс→2 шага + fake_usercmd без player_move; prediction_error (not-predicted/corrected+лог/teleport/singleplayer);
calc_t/interpolate (lerp, snap>128, hull-change viewofs); onground/moving (z-only не moving) + correction smoothing (nosmooth, smoothtime<0→0.1);
trace_model (unrotated endpos/plane, rotated yaw); sound/event гейты; texture/surface bounds; init hull enum + лог; set_solid_entities (world-first, гейты);
prediction_loop (2 команды, processedfuncs, результат (1,2)).

## DEDUP wave1E

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml` — по правилу волны; в коде dep не используется, см. ниже).

- **Заменено**: ничего — тождественных канону типов в файле нет (`byte`/`vec_t`/`qboolean`/`string_t` не определены, поля — примитивы `i32`/`f32`/`u16` и т.п.).
- **Оставлено локально (2)**: `Vec3` — tuple-struct `Vec3(pub [f32; 3])` с extra-impls, которых нет у канона (`ZERO`-tuple-инициализация как есть, `null`/`is_null`/`is_null2`/`length`/`ma`/`lerp_to`, `Add`/`Sub`/`Mul<f32>`), доступом `.0[i]` (77 мест) и конструкциями `Vec3([...])` — против канонического struct `Vec3{x,y,z}` с полями `.x/.y/.z`; замена только `pub use` сломала бы все обращения. `Mat4` — вложенный `[[f32; 4]; 4]` (индексация по строкам в matrix-хелперах) против плоского канонического `matrix4x4 = [f32; 16]` (имя `Mat4` в каноне также отсутствует).
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W1-B040 cargo test`): lib 0, интеграционный `tests/tests.rs`: `test result: ok. 24 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out`, doc-tests 0 — итого **24 passed, 0 failed**.

## DEDUP wave1F

Канон: `xash3d-rs/xtypes` (dep уже был добавлен в wave1E; в коде по-прежнему не используется — тождественных замен нет).

- **Заменено**: ничего (0) — перепроверка wave1E: канон обрёл `new`/`ZERO`/`From<[f32;3]>`/`Index`, но нижеследующие shape/extra-impls по-прежнему с каноном несовместимы (`byte`/`vec_t`/`qboolean`/`string_t` не определены, поля — примитивы).
- **Оставлено локально (2)**: `Vec3` — tuple-struct `Vec3(pub [f32; 3])` с extra-impls сверх канона (`null`/`is_null`/`is_null2`/`length`/`ma`/`lerp_to`, операторы `Add`/`Sub`/`Mul<f32>`; `new`/`ZERO` локальные tuple-инициализации) и доступом `.0[i]`/конструкциями `Vec3([...])` по всему файлу и тестам — против канонического struct `Vec3{x,y,z}`; `Mat4` — вложенный `[[f32; 4]; 4]` (индексация по строкам в matrix-хелперах) против плоского канонического `matrix4x4 = [f32; 16]`.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W1-B040 cargo test`): lib 0, интеграционный `tests/tests.rs`: `test result: ok. 24 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out`, doc-tests 0 — итого **24 passed, 0 failed**. `target/` и `Cargo.lock` в батче удалены.

## DEDUP Vec3

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }`, dep уже был). Локальный tuple `Vec3(pub [f32; 3])` удалён, заменён одной строкой: `pub use xtypes::{Vec3, vec3_t};` — канонический struct `{x,y,z}` с `new`/`ZERO`/`From<[f32;3]>`/`Index`/`IndexMut`/`dot`/`length`/`normalized`/`lerp`/`ma`/`Add`/`Sub`/`Mul<f32>`.

- **Удалено локального**: tuple-struct `Vec3` — 1; inherent impl — 1 блок, 8 методов (`ZERO`, `new`, `null`, `is_null`, `is_null2`, `length`, `ma`, `lerp_to`); operator impls — 3 (`Add`, `Sub`, `Mul<f32>`, все даёт канон, синтаксис вызовов `+`/`-`/`*` не менялся). `use std::ops::{Add, Mul, Sub}` удалён за ненадобностью. Free helper fn добавлено: **0** (каждому impl нашёлся канонический эквивалент, см. `ma` ниже; inherent impl на канон не вешался).
- **`.0[i]` доступ**: было `src/lib.rs` 78 вхождений (77 исполняемых + 1 в doc-комментарии удалённого блока), из них внутри удалённого impl — 32, вне impl — 45; `tests/tests.rs` — 5 вхождений (4 строки). Стало: **0 и 0**. Вне impl переписано 45: через `.x/.y/.z` — 36 (`origin`×12 в `matrix_from_entity`, `normal`×9 + `out`×3 в positive-plane, `v`×3 в i-transform, `mins`/`maxs` в format-логе×6, `d_origin`×3 в snap-проверке), через канонический `Index` `angles[PITCH|YAW|ROLL]` — 9 (константы PITCH/YAW/ROLL сохранены). В тестах переписано 5: `approx` → `a[i]-b[i]`×2 (Index по переменной), `pmove.origin.x +=`×1, `pred.viewofs.z`×2.
- **`Vec3([...])` конструкции**: было 8 в `src/lib.rs` (6 внутри удалённого impl: `ZERO`/`new`/`ma`/`Add`/`Sub`/`Mul`; 2 снаружи: `matrix_vector_i_transform`, `matrix_transform_positive_plane`). Стало 0; обе внешние → `Vec3::new(...)`. `Vec3::new` в src стало 3 (2 матричных + 1 прежний в `apply_static_particle`), `Vec3::ZERO` — 38 в src и 9 в тестах без изменений числа (теперь каноническая константа).
- **`lerp_to` → `lerp`**: локальный `lerp_to(frac, end) = start + frac*(end-start)`; канонический `lerp(end, frac)`. Переписано вызовов: **1** (`start.lerp_to(trace.fraction, end)` → `start.lerp(end, trace.fraction)` в `pfn_trace_model`); внутренний `.ma(` внутри `lerp_to` удалён вместе с impl.
- **`ma` (важно, семантика)**: локальный `a.ma(scale, b) = a + scale*b`, канонический `x.ma(scale, add) = add + x*scale` — сигнатуры одинаковые `(scale, Vec3)`, но роли receiver/add обратные, прямой вызов `a.ma(s, b)` по канону дал бы `b + a*s` (другая семантика). Поэтому все **6** исполняемых вызовов вне impl переписаны с обменом receiver/add, результат тождественен локальному: `cd.velocity.ma(k, state.basevelocity)` → `state.basevelocity.ma(k, cd.velocity)` (1, `pm_check_moving_ground`); `from.playerstate.origin.ma(t, d_origin)` → `d_origin.ma(t, from.playerstate.origin)`, аналогично `velocity`/`punchangle`/`view_ofs` (4, `interpolate_predicted`); `predicted.lastorigin.ma(d, delta)` → `delta.ma(d, predicted.lastorigin)` (1, `apply_correction_smoothing`). Итого 6, в комментариях у сайтов оставлена пометка про обмен.
- **`null`/`is_null`/`is_null2`/`length`**: `null()` → канонический `Vec3::ZERO`, вызовов было **0** (ни в src, ни в тестах), helper не понадобился. `is_null` — **4** вызова, `is_null2` — **1**, `length` — **1** (`delta.length()` в `cl_check_prediction_error`): все теперь канонические (у канона by-value `self` против локального `&self`; `Vec3: Copy`, тексты вызовов не менялись, семантика та же).
- **Оставлено локально (1)**: `Mat4 = [[f32; 4]; 4]` (`pub type Mat4`, строка 665) — вложенный массив с индексацией по строкам в matrix-хелперах против плоского канонического `matrix4x4 = [f32; 16]` (имени `Mat4` в каноне нет); миграция не делалась. Free helper fn под Vec3: **0**.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W1-B040 cargo test`): lib 0, интеграционный `tests/tests.rs`: `test result: ok. 24 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out`, doc-tests 0 — итого **24 passed, 0 failed**. `Cargo.lock` в батче удалён после прогона (target — в `/tmp/opencode/dedup-W1-B040`, вне батча).

## REALIZATION cleanup (W1-B040)

Состояние на диске перед работой (проверено; mtime файлов старые, параллельного писателя нет): задание говорило «2 todo!()», фактически в `src/lib.rs` было **15 исполняемых** `todo!()` — 14 дефолтов `PmoveEngine` + `cl_predict_movement` (плюс 2 упоминания в doc-комментариях lib.rs и 2 в комментариях tests.rs). Все заменены реальными телами, сигнатуры/API и тесты (24) сохранены, чистая pmove-логика не реструктурировалась.

Нейтральные дефолты трейта (no-hit/identity, сверено с C-вызывающими в `xash3d/engine/common/pm_trace.c`, `pm_surface.c`, `cl_pmove.c`):

- `clip_move_to_entity`: `allsolid=false, startsolid=false, fraction=1, endpos=end` (остальные поля трейса — как предустановил вызывающий, как no-DLL ветка `CL_ClipPMoveToEntity`).
- `player_trace_ext`: `PmTrace{fraction:1, endpos:end, ent:-1, ..Default}` — инициализация `trace_total` в C.
- `test_player_position`: пишет no-hit трейс в `*ptrace` (`fraction:1, endpos:pos, ent:-1`) и возвращает `-1` — C «didn't hit anything».
- `hull_point_contents` / `world_point_contents`: `CONTENTS_EMPTY` (C: отсутствующий халл → `CONTENTS_NONE`=`-1`; moveent-вызывающие трактуют EMPTY как «не внутри» и пропускают).
- `hull_for_bsp`: `(HullHandle::default(), Vec3::ZERO)` — identity offset (вызывающие делают `p - offset`).
- `recursive_hull_check`: `fraction=1, endpos=end` (plane/ent не трогаются; `pfn_trace_model` и так пересчитывает endpos).
- `trace_texture` / `trace_surface`: `None` (C: NULL без brush-поверхности).
- `play_sound` / `playback_event_full` / `player_move_init`: тихий no-op.
- `player_move`: identity no-op (pmove остаётся как после `cl_setup_pmove`).
- `post_run_cmd`: identity no-op, `*to` не трогается (вызывающие предсидуют `*to` результатом finish / копией `from`).
- `pmove_init` / `setup_hulls` / `get_hull_bounds`: уже были neutral no-op/`None`, без изменений.
- `cl_predict_movement(_engine)`: честный no-op — в C он читает/мутирует глобалы `cls/cl/netchan/refdef/host`, которых в этом порте нет, а сигнатура не несёт состояния; реальный проход интегратор собирает из `run_prediction_loop` + хелперов (см. NEEDS выше).

- **Тесты**: `CARGO_TARGET_DIR=/tmp/opencode/real-w1b040c cargo test` — lib 0, `tests/tests.rs` **24 passed, 0 failed**, doc-tests 0. Дополнительно прогонялся временный тест дефолтов пустого `PmoveEngine` (все методы + компоновка через `pfn_trace_model`/`cl_true_point_contents`/`cl_run_usercmd`): 2 passed, после проверки удалён — штатный набор остался 24. `Cargo.lock` после финального прогона из батча удалён, `todo!`/`unimplemented!` в `src/` и `tests/` — 0.

## PLAYER PHYSICS (W1-B040 — аудит, реализация в W2-B074)

Аудит: `cl_pmove.c` портирован честно (setup/finish, physents,
prediction), но трейты — нейтральные no-hit дефолты (`player_move` =
identity no-op): DLL `pfnPlayerMove` в репозитории нет. Реальный шаг
игрока реализован в W2-B074 (`w2_b074::player_step`, константы
sv_gravity=800/friction=4/stopspeed=100/maxspeed=320 из `sv_main.c`).

Интегратор (W2-B019): каждый кадр строить `w2_b074::PlayerMoveInput`
из `UserCmd` этого батча (`forwardmove/sidemove/upmove/buttons/
viewangles/msec` — поля 1-в-1) и `PlayerState` из
`LocalState/ClientData`-снапшота (origin — ЦЕНТР халла; спавн-ступни
z=64 -> центр 100 для пола 64 при hull1), звать
`w2_b074::player_step(&state,&input,&world,&cfg)`, результат
(`origin/velocity/onground/view_ofs/usehull`) класть обратно в
predicted-state и в `w2_b026::FrameViewState` (view_ofs=28 стоя/12
присед). dt-источник — `UserCmd.msec` (сплит >50мс — `cl_run_usercmd`).

Стабы остаются: `PmoveEngine::player_move/post_run_cmd` (DLL),
`cl_predict_movement` (глобалы cls/cl — интегратор собирает из
`run_prediction_loop`). BSP-трейс для шага — `w2_b074::BspHullWorld`.
Тесты батча без изменений: 24 passed.

## PM RUN (W1-B040 — собранный `cl_predict_movement`)

**Аудит трейтов против C.** Клиентский шаг — `CL_RunUsercmd`:
setup -> `clgame.dllFuncs.pfnPlayerMove(pmove, false)`
(cl_pmove.c:1012) -> finish -> `pfnPostRunCmd`. Шаг DLL внутри
ползвала те же колбэки `playermove_t` (pm_defs.h), что серверный:
`PM_PlayerTrace[Ex]`, `PM_TestPlayerPosition[Ex]`, `PM_TraceLine[Ex]`,
point/hull contents, `PM_HullForBsp`, `PM_TraceModel`,
trace texture/surface, model bounds, particle/sound/event,
`PM_StuckTouch` — в трейсе `PmoveEngine` это
`player_trace_ext/test_player_position/hull_point_contents/
hull_for_bsp/world_point_contents/recursive_hull_check/
trace_texture/trace_surface/clip_move_to_entity/play_sound/
playback_event_full` (+ свободные `pfn_*` обёртки батча). Самому
`CL_PredictMovement` из DLL нужны только `player_move` (+ `post_run_cmd`
в fake/unpredicted ветках); движковых швов у него три:
`CL_SetSolidEntities()`, `CL_SetSolidPlayers(playernum)`,
`CL_SetIdealPitch()`.

**Реализовано.** Старая сигнатура `cl_predict_movement(_engine)`
нести состояние не могла (это и была причина no-op), поэтому тело
собрано с состоянием параметром — сигнатура заменена (breaking;
внешних вызывающих в репозитории нет — проверено grep по всем
`*.rs`, фасад крейт только реэкспортирует):

```rust
pub fn cl_predict_movement(
    engine: &dyn PmoveEngine,
    pmove: &mut PlayerMove,
    state: &mut PredictMovementState,
    params: SetupParams,
) -> Option<(usize, usize)>
```

`PredictMovementState` — все бывшие глобалы полями: `active`
(cls.state), `demoplayback/refdef_cmd/cl_viewangles` (refdef),
`predict_enabled/local_client/local_weapons/is_predicted` (cvars +
`CL_IsPredicted()`), `frame: LocalState` + `frame_time`
(cl.frame), `playernum/parsecountmod/parsecount`, `ack/
outgoing_command` (netchan), `realtime/frametime` (host),
`cl_time/last_outgoing_command` (unpredicted PostRunCmd),
`maxclients/maxvelocity/nosmooth/smoothtime/showerror`,
`ground_entity_origins: Option<(Vec3,Vec3)>` (cur/prev земли),
`predict: Vec<LocalState>(128)`, `commands: Vec<RunCmd>(128)`,
`predicted: PredictedState`, `last_prediction_error{,_msg}`.
В трейт добавлены дефолт-no-op швы (интегратор оборачивает
существующие свободные `cl_set_solid_entities`/
`cl_set_solid_players`):

```rust
fn set_solid_entities(&self, _pmove: &mut PlayerMove) {}
fn set_solid_players(&self, _pmove: &mut PlayerMove, _playernum: i32) {}
fn set_ideal_pitch(&self) {}
```

Все три ветки C собраны на существующих хелперах батча:
(1) fake `cl_lw` (`(!predict_enabled || local_client) &&
local_weapons`): seed `predict[parsecountmod]` из frame, solids,
`run_prediction_loop`, predicted напрямую из frame client
(usehull — из последнего `to`, как post-loop `from` в C;
correction/moving сброшены, onground=-1);
(2) unpredicted (`!is_predicted`): один
`engine.post_run_cmd(from, to, refdef_cmd, !predict_enabled,
cl_time, last_outgoing_command)` по frame-копиям, predicted из
результата;
(3) predicted: seed, solids, `run_prediction_loop`, затем
`calc_prediction_t` по senttime слотов `(parsecountmod+k)`/
`(+k+1)` (k восстановлен по слотам), `interpolate_predicted`,
`update_predicted_onground(ground_entity_origins)`,
`apply_correction_smoothing`, `lastorigin=origin`,
`set_ideal_pitch()`, и `cl_check_prediction_error` безусловно в
конце ветки (outcome+лог — в state). Возвращает слоты цикла
`(prev_from, last_to)` или `None`.

**Отклонение (осознанное):** интерполяция берёт *предыдущий* слот
`prev_from` от `run_prediction_loop`, а не C-шные post-loop
`from==to` (нулевая дельта — баг оригинала, см. отклонение 4 выше);
в остальном порядок/поля как в C. Запись cvar `cl_smoothtime=0.1`
при `<=0` внутри smoothing-ветки остаётся за интегратором
(`apply_correction_smoothing` возвращает эффективное значение,
здесь оно игнорируется). `AngleVectors` по refdef и
`CL_SetUpPlayerPrediction(0,0)` — no-op/внешнее состояние
интегратора, как было.

**Остаток:** дефолт `PmoveEngine::player_move` по-прежнему identity
(DLL `pfnPlayerMove` в репозитории нет): с голым движком предсказание
не двигает игрока — реальный клиентский шаг даёт реализация
`player_move` интегратора (тот же алгоритм, что серверный
`pm_move_step` в W1-B049, на типах этого батча; либо адаптер
`w2_b074::player_step`). `post_run_cmd`-дефолт тоже identity.

**Тесты** (baseline 24 passed -> +3 новых): 
`predict_movement_predicted_branch_interpolates` (2 команды по
1 unit: predicted.x=1.5 при t=0.5, solids/pitch по одному разу,
ошибка предсказания Corrected{0}),
`predict_movement_fake_and_unpredicted_branches` (fake: predicted
из frame client; unpredicted: один PostRunCmd с
runfuncs=!predict, без player_move; inactive: полный no-op),
`predict_movement_flat_floor_forward_gravity_jump` (тестовый
FlatEngine-stand-in DLL-шага: падение с z=100 садится на пол z=36
с onground=0, forwardmove с земли двигает predicted.x>20, прыжок
с земли уводит predicted.z>40 при vz>0 и onground=-1).
Проверка: `CARGO_TARGET_DIR=/tmp/opencode/rt-w1b040pm cargo test` —
**27 passed, 0 failed** (doc 0; предупреждения только из dep
xtypes, своего крейта 0), `cargo fmt` применён. Разделы выше про
no-op `cl_predict_movement` настоящим superseded.
