# W2-B018 — FIX PASS summary

Крейт `w2_b018`, источник: `engine/client/cl_game.c`. Трогалась только `batches/W2-B018/`.

## Исправлено

- `error[E0277]: the trait bound [wrect_t; 256]: Default is not satisfied`
  (`src/lib.rs:739`, поле `FontState.rects`): у `FontState` убран `Default`
  из `#[derive(...)]`, добавлен ручной `impl Default for FontState`:
  `valid: false, texture: 0, rects: [wrect_t::default(); 256]`
  (`wrect_t` — `Copy + Default`, поэтому повтор элемента корректен).
  Тот же приём уже используется для `SCREENINFO` выше в файле.
  Семантика/значения по умолчанию и публичный API не изменились
  (нули/false — как дал бы derive), поведение движка не изобреталось.

## Проверка: `cargo test` — GREEN

Дословно (последний прогон):

```
running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests w2_b018

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

Тестов в кройте нет (`tests/` пуст, `#[test]` в `src/lib.rs` отсутствует) —
`0 passed` выше является фактическим результатом, тесты не выдумывались.
Остались только предупреждения `non_upper_case_globals` на C-именах
`kRender*` (строки 86–92) — на компиляцию не влияют, имена API не трогали.

## Остающиеся стабы / NEEDS (не трогались — были в исходном порте)

- Трейт `EngineHost` (`src/lib.rs:556–692`): 113 методов по умолчанию —
  `todo!("live engine: …" / "client DLL: …" / "engine: …")` (GL/звук/FS/сеть,
  pmove-трейсы, загрузчик client DLL, `CL_CreateMove`, HudText и т.д.).
  Реализации должны дать интегратор живого движка / client.dll мода.
- Типы, помеченные `dedup` (строка 195 и далее), — интегратор мёржит с
  главными определениями в крейтах `const.h`/`cdll_int.h`/`client.h`/`triangleapi.h`.
- Упрощения, уже отмеченные в коде: `info_set_value_for_star_key` без
  эвристики вытеснения `Info_KeyImportance` (строки 522–526);
  `COM_ParseFile` без кавычек/комментариев (строка 1167).

## REALIZATION PASS (W2-B018): `todo!()` 113 → 0

Диск перед правкой: `src/lib.rs` mtime 2026-12-12 17:57, sha256
`1b9fde305cb21e3c88c3a2de749f3faa3c4d039863d2734ecda85da09d745263` —
совпал с прочитанным, конкурентного писателя не было (SUMMARY.md не тронут
с 2026-12-12 18:10). Расхождение с постановкой: там «2 todo!()», по факту
`grep -c 'todo!' src/lib.rs` = **115** (113 тел дефолтов `EngineHost` +
2 упоминания в док-комментариях). Закрыты все 113 тел + оба комментария;
структура файла не перестраивалась, трогалась только `batches/W2-B018/`.

Итог: `grep -rn 'todo!\|unimplemented!\|panic!' src tests` — пусто.

### API сохранён

Сигнатуры сверены скриптом до/после: все 205 `fn` (имя+параметры+возврат)
идентичны. Менялись только тела дефолтов `EngineHost` и 2 док-комментария
(шапка модуля и трейта). Методы остались `provided` с дефолтами (не
`required`) — пустой `impl EngineHost` у интегратора компилируется и
безопасно работает как neutral-хост.

### Раскладка по 113 методам

- **69 void-хуков → `{ }` no-op**: GL (`draw_stretch_pic`, весь
  `gl_*`-блок, `pic_*`, `con_set/restore_font`), звук
  (`start/stop_sound`, background-треки), консоль/cvar-сеттеры
  (`cbuf_add_text`, `msg_print/msg_dev`, `cvar_direct_set/register/full_set`),
  мышь/окно (`warp_mouse`, `activate/deactivate_mouse`), pmove/события-инициаторы
  (`register/reset_event`, `remove_efrags`, `kill_dead_beams`, все
  `init_*/free_*`, `sequence/mobile_init`, `vgui_*`), сеть
  (`net_config`, `net_out_of_band_print`, `datagram_write_string_cmd`),
  DLL мода (`dll_init/shutdown/redraw/studio_event/create_move`,
  `f_fill_exports`, `free_library`), `hudtext_dispatch`,
  `write_demo_user_message`, `mod_unload_sprite`.
- **37 возвратных → нейтральный NULL-путь C**: `0` (`register_sound` —
  невалидный handle, `get_sprite_texture/tex_format`, `key_get_key`,
  `con_draw_character/string` — advance 0, `box_in_pvs` — не видимо),
  `(0,0)`/`(0,0,0)` (`get_texture/sprite_parms`, `con_draw_character_len`,
  мышь/окно), `None` (`get_sfx_name`, `fs_load_file`, `mod_handle`,
  `cvar_find_flags`, `pm_trace_texture/surface` — как NULL-гарды
  `pfnTraceTexture` в C, `cmdline_parm`, `cursor_pos_if_mignore`,
  `dll_get_user_entity`), `false` (`fs_file_exists/write_file`,
  `mod_load_hud_sprite`, `load_library`, `proc_exists`,
  `dll_initialize`, `r_init_render_api` — дефолт не врёт success,
  которого не было; `net_is_local_address`, `add_visible_entity`),
  `event_index → 0` (C `CL_EventIndex`: не найден = 0),
  `true_point_contents → CONTENTS_EMPTY`,
  `world_to_screen → ([0;3],0)`, `light_for_point → [0,0,0]`,
  `text_message_parse → Vec::new()`, строки → `""`.
- **7 чистых/полупреальных дефолтов (C-логика, не ноль)**:
  - `angle_vectors_forward` — настоящий forward из `mathlib.c`
    `AngleVectors`: `[cp*cy, cp*sy, -sp]` (pitch/yaw → rad).
  - `net_compare_adr` — `NET_CompareAdr` (network.c): kind различается →
    0; loopback (kind=1) равны всегда → 1; IP (kind=3): addr+port → 1/0.
  - `net_adr_to_string` — `NET_AdrToString`: loopback → `"loopback"`,
    IP → `"a.b.c.d:port"`, прочие kind → `""` (в C NULL без IPX).
  - `net_string_to_adr` — `NET_StringToAdr` без DNS: out зануляется,
    `localhost`/`loopback` (без регистра) → kind=1; числовой
    dotted-quad `a.b.c.d[:port]` (порт через `q_atoi`, как C) → kind=3;
    хостнейм/мусор → `false` + нулевой out. DNS-резолв и `inet_aton`-формы
    — переопределение интегратора.
  - `utf_process_char` — бестейтсовый первый байт `Con_UtfProcessCharForce`
    (console.c): `<=0x7F` как есть (ASCII точно), `>=0x80` → 0
    (ожидание продолжения / `>=0xF8`). Stateful multibyte-аккумуляция
    требует состояния хоста — не дефолт.
  - `random_float` → `_min.min(_max)`: детерминированная нижняя граница
    (без RNG-состояния в трейте настоящий `Com_RandomFloat` невозможен;
    живой RNG переопределяет интегратор).
  - `pm_player_trace_ext` → честный no-hit: `ent=-1, fraction=1.0,
    endpos=end`, solid-флаги false (как C-трейс без попаданий; настоящий
    PM-трейс — интегратор).

### Не стабы, оставлены по постановке «только тела todo»

- Задокументированные упрощения чужих файлов: эвристика вытеснения
  `Info_KeyImportance` в `info_set_value_for_star_key`, кавычки/комментарии
  `COM_ParseFile` в `CL_InitCDAudio` (при интеграции с infostring/common).
- Типы `dedup` — слияние интегратором (как раньше), игровой движок/DLL
  мода — переопределения `EngineHost` интегратором живого движка.

### Проверка: `cargo test` GREEN

Тестов раньше не было (0). Добавлен `tests/realization.rs` — 5 тестов на
пустом `impl EngineHost` (AngleVectors по mathlib, utf ASCII/pending +
граница random, net-adr compare/format/parse по network.c включая
`false`+zero на мусоре, нейтральные скаляры/no-hit трейс, smoke
`CL_PointContents`/`CL_InitCDAudio`/`CL_GetEntityByIndex`/рендер-путей
на neutral-хосте без паник). Команда и результат:

```
CARGO_TARGET_DIR=/tmp/opencode/real-w2b018 cargo test
running 5 tests ... test result: ok. 5 passed; 0 failed
(+ 0 unit, 0 doc-tests) — GREEN
```

Остаются только 7 предупреждений `non_upper_case_globals` на C-именах
`kRender*` (pre-existing, на компиляцию не влияют). До realization:
`grep -c 'todo!' src/lib.rs` = 115, `cargo test` = 0 passed.

### Независимая верификация (W2-B018c, повторный прогон)

Правки выше уже были на диске от конкурентного писателя (lib.rs
19:01:04, тесты 19:01:24, этот раздел 19:01:57) — не перезаписывались.
Проверено заново: `CARGO_TARGET_DIR=/tmp/opencode/real-w2b018c cargo test`
— GREEN, 5 passed / 0 failed (+0 unit, +0 doc); сигнатуры всех 205 fn
идентичны дореализационному оригиналу; `todo!/unimplemented!/panic!`
в `src`+`tests` нет (115 → 0). Чистые дефолты сверены с C в
`xash3d/` (mathlib.c AngleVectors, console.c UtfProcessCharForce,
network.c NET_CompareAdr/AdrToString/StringToAdr, cl_events.c
CL_EventIndex) — совпадают.

## ENTITY RENDER (2026-12-19, W2-B018)

### Аудит до правки

- `ClEntity` (`src/lib.rs`, dedup-обрезка `cl_entity_t`): были только
  `index/spectator/movetype/effects/modelindex/solid/rendermode`.
  `origin/angles/sequence/frame/skin/scale/animtime/framerate/body/
  controller/blending/renderamt/rendercolor/renderfx/aiment` — **отсутствовали**
  (в C это curstate `entity_state_t`, см. `xash3d/common/entity_state.h`).
  Latched-полей не было вообще.
- `CL_AddEntity`-подобного пути **не было**: список `ClGame.entities`
  наполнялся только `CL_InitEdicts` (векторы дефолтов) и ручными правками
  полей; `CL_GetEntityByIndex`/`CL_FreeEntity`/`CL_ClearWorld`/`CL_ClearEdicts`
  существовали и работали. `EngineHost::add_visible_entity` — neutral-хост
  (возвращает false без переопределения), vis-гейт C `CL_AddVisibleEntity`
  не портирован ( frustum/PVS — чужая зона, GL-рендер W2-B019/w3_b015).

### Что добавлено (только W2-B018)

1. `ClEntity` расширен curstate+latched полями (см. doc-комментарий на
   структуре): origin/angles/sequence/frame/colormap/skin/scale/effects/
   rendermode/renderamt/rendercolor/renderfx/animtime/framerate/body/
   controller/blending/velocity/mins/maxs/aiment/weaponmodel/entity_type/
   number + prevorigin/prevangles/prevanimtime/prevframe/prevsequence/
   prevcontroller/prevblending/sequencetime + `active/is_player/is_viewent/
   gaitsequence`. Старые поля и дефолты не менялись (zero/false).
2. Реальный минимальный список (`impl ClGame`, блок ENTITY RENDER):
   - `edict_upsert(ent) -> Option<usize>` — add/update по `ent.number`:
     temp (`index==0`) → `effects=0` как C `CL_AddEntity` (cl_game.c:2437);
     latched := предыдущий curstate до перезаписи (первый апсерт — prev==сам
     стейт, без рывка); `number<0` → None (dll user entity); vis-гейт
     сознательно не фильтруется (тип ET_* принимается всегда — отсекает
     интегратор).
   - `edict_push(ent) -> usize` — append для temp/позиционного пути
     (prev инициализируется из самого стейта, `index==0` сохраняется).
   - `edict_remove(number)` / `edict_remove_slot(slot)` — зануление слота
     (inactive); host-хуки remove_efrags/kill_dead_beams вызывающий зовёт сам.
   - `active_render_entities() -> Vec<&ClEntity>` и
     `render_entities() -> impl Iterator<Item=&ClEntity>` — фильтр
     `active && modelindex>0 && index!=0` (мир отсечён → brush-путь).
   - `edict_snapshot(number)`, `edict_is_alive(number)`,
     `ClEntity::is_active()`.
3. Адаптеры (зависимости `w3_b023`/`w3_b021` — path, см. Cargo.toml):
   - `ClEntity::to_entity_lite() -> EntityLiteLite` — снапшот полей 1:1
     с `w3_b023::EntityLite` (+ `modelindex`, которого у EntityLite нет).
     Источник истины полей — `ClEntity`, цель при dedup-merge заменяется
     настоящим EntityLite конструктором полей.
   - `ClEntity::to_sprite_entity_state() -> SpriteLite` — 1:1 с
     `w3_b021::SpriteEntityState` (+ modelindex); `scale<=0 → 1.0`
     (в entity_state_t scale 0 = «не задана», оба рендера так трактуют).
   - `ClGame::render_entities()` — итератор кадра для обоих путь.

### Тесты (`tests/entity_render.rs`, 4 теста)

Synthetic .mdl (1 кость, 1 треугольник (0,0,0)/(10,0,0)/(0,10,0), парсится
настоящим `w3_b023::parse_studio_model`) + synthetic SpriteModel (1 кадр):
- `studio_synth_entity_verts_offset_by_origin`: entity на (100,200,300) →
  `draw_studio_entity` по `RecordingGl` → вершины ровно (100,200,300),
  (110,200,300), (100,210,300).
- `studio_upsert_latches_prev_and_moves_verts`: второй upsert сдвигает
  `prevorigin` на прежний origin, вершины следуют новому origin.
- `sprite_synth_entity_quad_offset_by_origin`: entity (100,50,0), кадр
  (up 10/down -10/left -5/right 5) → квад (95,40,0)…(105,60,0) через
  `draw_sprite_model` и `RealSpriteGl::recording()` эмиттер.
- `entity_list_add_update_remove_and_filters`: мир/модель-0/temp отсечены
  из render-списка, remove гасит слот, upsert number<0 → None.

### Спека для интегратора W2-B019 (каждый кадр)

```
// один раз на модель (load model once):
cargo-зависимости: w2_b018, w3_b023 (studio), w3_b021 (sprite)
header = w3_b023::parse_studio_model_file("models/player/gsg9/gsg9.mdl")?;  // или parse_studio_model(&bytes)
gl-текстуры: переписать header.textures[i].index GL-id'ом после загрузки
             (до этого там файловый оффсет палитры — draw свяжет 0/мусор)

// каждый кадр:
for e in game.render_entities() {           // или active_render_entities()
    match model_kind_by_modelindex(e.modelindex) {
      Studio => {
        let lite = e.to_entity_lite();
        let mut el = lite_to_entity_lite(&lite);  // конструктор полей 1:1 (см. тест)
        let polys = w3_b023::draw_studio_entity(&mut renderer, &header, &mut el, gl, time, fullbright, rng);
      }
      Sprite => {
        let se = e.to_sprite_entity_state();        // → w3_b021::SpriteEntityState 1:1
        let r = w3_b021::draw_sprite_model(&se, &handle, &mut latched, &ctx);
        if let Some(r) = r { w3_b021::emit_sprite_quads(&r, gl); }
      }
      Brush/None => { /* ваш w3_b015 draw_brush_model */ }
    }
}
```

Примечание: `draw_studio_entity` мутирует `EntityLite` (setup_bones пишет
sequence/prevframe) — для следующего кадра адаптер пересобирается из
`ClEntity` заново (prev-значения уже в latched слота).

## WEAPONS/HUD (2026-12-19, аудит + минимальный реальный API)

### Аудит против C

- **`CL_HUD_Redraw`/`CL_ProcessHUDRedraw` в движке НЕТ.** HUD рисует
  `client.dll` мода: движковая `CL_DrawHUD` (cl_game.c:1021) = screenfade +
  crosshair + centerprint, затем `clgame.dllFuncs.pfnRedraw(cl.time,
  intermission)`. В порте это уже есть: `ClGame::CL_DrawHUD` +
  `cl_draw_hud_state` (понижение состояния), `host.dll_redraw` — neutral no-op
  по умолчанию (живой переопределяет интегратор). Здоровья/брони/патронов в
  cl_game.c нет и быть не должно: health — `cl.frame.client.health` →
  `cl.refdef.health` (client.h), armor/ammo — чисто client.dll-состояние.
- **viewent setup в порте отсутствовал.** В C: `V_SetupRefDef` (cl_view.c:44-49)
  каждый кадр пишет `clgame.viewent.curstate.{modelindex=predicted.viewmodel,
  number=index=playernum+1, entityType=ET_NORMAL}`; `CL_WeaponAnim`
  (cl_frame.c:692) ставит seq/starttime/latched prev-бленд; `R_DrawViewModel`
  (gl_studio.c:3724) гейтит (thirdperson / health<=0 / viewentity!=playernum+1 /
  !model), ставит `frame=0, framerate=1, scale=1, animtime=weaponstarttime,
  sequence=weaponseq`, depth-range hack. В порте были только голый
  `ClGame::viewent: usize` (индекс в `entities` — коллизия со слотом 0/world!)
  и `pfnGetViewModel`, возвращающий индекс; setup не было, `weaponseq/
  weaponstarttime` (client.h:205-206) не было.
- **W3-B023 viewent-ветки**: `is_viewent` пробрасывается в
  `cull_studio_model` (lefthand-hide), `studio_setup_transform` (инверсия
  столбца при lefthand), `set_remap_colors` (viewent→player colors) — все
  три реальны и покрыты. `draw_studio_entity` принимает любой `EntityLite`
  (is_viewent не гейтит отрисовку — решает вызывающий: C `R_DrawViewModel`
  зовёт `StudioDrawModel(STUDIO_RENDER)` только при открытых гейтах).
  `R_DrawViewModel`/`R_RunViewmodelEvents`/`R_DrawStudioModelInternal`
  в W3-B023 НЕ собраны (уже отмечено в NEEDS SUMMARY W3-B023 п.2) — сборка
  на стороне движка; здесь добавлен только клиентский setup в W2-B018.
- **Коллизия слота**: `ClEngine`/`clgame.viewent` в C (`client.h:416`) —
  `cl_entity_t` ВНУТРИ `clgame_static_t`, не слот в `entities`. Порт трактовал
  `viewent` как индекс → слот 0. Исправлено embedded-слотом `viewent_entity()`
  (legacy-поле `viewent: usize` оставлено для совместимости `pfnGetViewModel`).

### Реализовано (только `batches/W2-B018/`)

- `HudState` (новый pub struct): `health/armor/ammo_primary/ammo_reserve/
  ammo_secondary/weapon_name/viewmodel_index/viewmodel_path/weaponseq/
  weaponstarttime` + `is_dead()/has_armor()/has_weapon()` + сеттеры
  `set_health/set_armor/set_ammo/set_weapon/set_viewmodel_path`. Дефолт CS:
  health=100, остальное 0/пусто. Поле `ClGame.hud` + latched weapon-поля
  (`weaponstarttime/weaponseq/viewent_animtime/prevsequence/prevanimtime/
  sequencetime`).
- `ClGame` шов: `hud_state()/hud_state_mut()`, `set_hud_health/armor/ammo`,
  `set_hud_weapon(name, modelindex, seq)` (CL_WeaponAnim-латчед при смене
  сиквенса), `hud_is_dead()`.
- `setup_viewent()` / `viewent_entity()` (V_SetupRefDef-кусок: number/index=
  playernum+1, ET_NORMAL, modelindex из HudState, is_viewent=true),
  `setup_viewent_frame(origin, angles)` (R_DrawViewModel: frame=0, framerate=1,
  scale=1, animtime/sequence из weapon*), `viewent_to_entity_lite(e)` →
  настоящий `w3_b023::EntityLite` 1:1 (без modelindex — резолв за интегратором).
- `viewmodel_visible(has_model, draw_viewmodel_cfg)` — дословные гейты
  `R_DrawViewModel`.
- Загрузка viewmodel: `load_viewmodel_from_host(host, path)` (VFS хоста →
  `w3_b023::parse_studio_model`), `load_viewmodel_file(path)` (диск →
  `parse_studio_model_file`), `default_viewmodel_path(name)` /
  `viewmodel_path(name)` ("ak47" → "models/v_ak47.mdl"), `LoadedViewModel
  {path, header}`, `LoadViewModelError`.

### Тесты (`tests/hud_viewmodel.rs`, 6 тестов)

- `hud_state_roundtrip_health_armor_ammo_weapon` — сеттеры→поля→геттеры.
- `hud_state_dead_gate_matches_c_refdef_health` — health<=0 режет viewmodel.
- `viewmodel_path_from_weapon_name` — нормализация имён.
- `synthetic_viewent_draws_at_origin_zero_polys_gt_zero` — synthetic viewent
  (is_viewent, origin 0) → `setup_viewent_frame` → `viewent_to_entity_lite`
  → `draw_studio_entity` через `RecordingGl`, polys>0, вершины в (0,0,0)… .
- `real_cs_v_ak47_loads_and_draws_as_viewent` — настоящий
  `Games/cs16/cstrike/models/v_ak47.mdl` (только при `CS16_DIR`; без него —
  ранний return, маршрут покрыт синтетикой). **На этой машине с
  `CS16_DIR=/home/heratxd/Games/cs16` тест реально прогнался и зелёный**
  (v_ak47.mdl 1,3M парсится, polys>0).
- `load_viewmodel_via_host_vfs` — VFS-хост + ошибка на отсутствующем файле.

### Спека для интегратора W2-B019 (каждый кадр / на смену оружия)

```rust
// один раз при загрузке/смене оружия (не каждый кадр):
use w2_b018::*;
let mut game = ClGame::default();
game.set_hud_health(100); game.set_hud_armor(50);
game.set_hud_ammo(30, 90, 0);
game.set_hud_weapon("ak47", /*modelindex*/ 7, /*seq*/ 0);   // CL_WeaponAnim-латчед внутри
let path = game.hud_state().viewmodel_path_for();           // "models/v_ak47.mdl"
let loaded = load_viewmodel_from_host(&mut host, &path)?;    // или load_viewmodel_file("/.../v_ak47.mdl")
let header = loaded.header;                                  // кэшировать; текстуры GL-id вписать в header.textures[i].index

// каждый кадр, перед отрисовкой мира/HUD:
game.time = t;                                              // уже есть в ClGame
if game.viewmodel_visible(true /*has_model*/, studio_cfg.draw_viewmodel) {
    let ce = game.setup_viewent_frame(vieworg, viewangles); // origin=камера, НЕ 0 (0 — только тест)
    let mut el = ClGame::viewent_to_entity_lite(&ce);
    let polys = w3_b023::draw_studio_entity(&mut renderer, &header, &mut el, gl, t, false, &mut rng);
}
game.CL_DrawHUD(&mut host, CL_ACTIVE);                      // внутри: fade/crosshair/centerprint → host.dll_redraw(time, intermission) — клиент.dll мода рисует цифры HUD, читая game.hud_state()
```

Заметки интегратору:
- `draw_viewmodel_cfg` — из `w3_b023::StudioConfig::draw_viewmodel`
  (`r_drawviewmodel`); `has_model` — `header` загружен (`Mod_Handle!=NULL`).
- Depth-range hack (gldepthmin..+0.3) и `R_RunViewmodelEvents`
  (STUDIO_EVENTS без RENDER) в W3-B023 не собраны — интегратор делает вокруг
  `draw_studio_entity` сам (depth range — GL-вызов хоста).
- `lefthand`: `StudioRenderer::left_hand()` уже учитывается внутри
  `draw_studio_entity` → `studio_setup_transform`; отдельно ничего не надо.
- Смена сиквенса оружия — только через `set_hud_weapon` (латчед prev-бленд
  готовится там же под `setup_bones` prev-seq crossfade W3-B023).
- `pfnGetViewModel` (legacy `viewent: usize`) НЕ использовать для кадра —
  звать `viewent_entity()`/`setup_viewent_frame()`.

### Проверка: `cargo test` GREEN по обоим

```
CARGO_TARGET_DIR=/tmp/opencode/rt-w2b018hud cargo test
  unit:            0 passed; 0 failed
  entity_render:   4 passed; 0 failed
  hud_viewmodel:   6 passed; 0 failed (+реальный v_ak47 при CS16_DIR)
  realization:     5 passed; 0 failed
  doc:             0 passed; 0 failed
CARGO_TARGET_DIR=/tmp/opencode/rt-w3b023hud cargo test
  unit:           33 passed; 0 failed
  doc:             0 passed; 0 failed
```

Baseline до правок: W2-B018 9 passed (0 unit + 4 entity_render + 5 realization),
W3-B023 33 passed. После: W2-B018 15 passed (+6 hud_viewmodel), W3-B023 33 passed.
`target/` в батчах нет (CARGO_TARGET_DIR вынесен), `Cargo.lock` убран из обоих батчей.
W2-B019 не тронут, коммитов нет.

## WEAPON ATTACK (2026-12-19, аудит + edge IN_ATTACK → fire seq)

### Аудит против C (`xash3d/engine/client/cl_frame.c`, `cl_game.c`, `gl_studio.c`, `cl_tent.c`, `common/const.h`)

- **`CL_WeaponAnim` уже портирован** (предыдущий пасс): `set_hud_weapon`
  делает latched prev-бленд (`viewent_prevsequence/prevanimtime/sequencetime`),
  `weaponseq/weaponstarttime`, зеркало в `HudState`; `setup_viewent_frame`
  отдаёт seq/starttime рендеру. В C (`cl_frame.c:692`): `weaponstarttime=0`,
  `weaponseq=iAnim`, при смене seq — prevsequence/prevanimtime (loop 2
  prevseqblending), `curstate.animtime=cl.time` (сразу), `frame=0`; затем
  `R_DrawViewModel` (`gl_studio.c:3724`) при `!weaponstarttime` ставит
  `weaponstarttime=cl.time` и рисует `sequence=weaponseq`. Порт то же.
- **Выстрел движок не создаёт.** `usercmd.buttons` (бит `IN_ATTACK = 1<<0`,
  const.h:659; `IN_ATTACK2 = 1<<11`) заполняет **client.dll мода** в
  `pfnCreateMove` (в порте: `EngineHost::dll_create_move(frametime, &mut
  usercmd_t, active)` — neutral-hook; живой путь: инпут интегратора →
  `dll_create_move` → `usercmd.buttons`). Попадание/урон/патроны — сервер +
  DLL оружия мода. Движковая часть атаки = только анимация viewmodel выше
  + muzzle-эффекты ниже. Поэтому здесь реализован **клиентский предикт**:
  edge IN_ATTACK → смена `weaponseq` на fire seq (это то, что в живом CS
  делает DLL вызовом экспорта `pfnWeaponAnim`/`CL_WeaponAnim`); при живой
  DLL интегратор зовёт `set_hud_weapon`/свой путь, а не этот edge.
- **Edge в движке НЕТ**: C нигде не детектит подъём/падение IN_ATTACK на
  клиенте (grep: только zoom в `cl_view.c:217`). Edge считала DLL мода.
  Порт хранит `prev_buttons` в `ClGame` и считает edge в
  `weapon_attack_frame` — без живой DLL это единственный источник.
- **Fire seq в C не выводится из имени**: DLL знает iAnim по оружию.
  В порте: главный путь — поиск по label в `StudioHeader.seqs`
  (доступен: `w3_b023::StudioHeader { seqs: Vec<StudioSeqDesc{label,..}> }`,
  парсер label читает `rd_cstr(buf, so, 32)`); fallback — таблица ниже.
  **Настоящий `v_ak47.mdl` проверен** (CS16_DIR, парсер W3-B023):
  6 seq — 0 `idle1`, 1 `reload`, 2 `draw`, 3 `shoot1`, 4 `shoot2`, 5 `shoot3`
  → idle резолвится label-префиксом "idle" в 0, fire — contains "shoot" в 3;
  таблица `(0,3)` для ak47 совпадает.
- **Muzzle flash в движке ЕСТЬ, но НЕ от кнопки** (обе ветки):
  1. `CL_AddEntity`-путь (`cl_frame.c:584`): если `ent.curstate.effects &
     EF_MUZZLEFLASH` (const.h:106, бит 2) — ELIGHT на `attachment[0]`
     (die=+0.05, цвет 255/180/64, radius 100); для viewent бит движок сам
     сбрасывает после аллока. Бит ставит сервер/DLL в entity_state
     (`sv_main.c` его же и чистит), не локальный IN_ATTACK.
  2. Tempentity `CL_MuzzleFlash(pos,type)` (`cl_tent.c:759`, экспорт в
     таблице `cl_game.c:3706`): спрайт `cl_muzzleflash[type%5]`, scale
     `(type/10)*0.1` (0→0.5), rnd frame, die=+0.01 — зовётся сервером
     через tempentity-сеть/DLL, не кнопкой.
  Итог по постановке: muzzle flash — **движковый эффект, источник флага
  серверный**. Порт даёт только предсказательный хендофф-бит (ниже);
  серверный ELIGHT/tempentity-путь — интегратор/рендер W2-B019+W3.

### Реализовано (только `batches/W2-B018/`; W3-B023 не тронут — seqs/label уже есть)

- Константы: `IN_ATTACK` (1<<0), `IN_ATTACK2` (1<<11), `EF_MUZZLEFLASH` (2).
- Поля `ClGame`: `prev_buttons`, `weapon_attacking`, `weapon_idle_seq`,
  `weapon_fire_seq` (-1 = не резолвнут), `viewent_effects` (хендофф-бит).
- Резолв: `resolve_weapon_idle_seq(header) -> Option<i32>` (label-prefix
  "idle", иначе 0; пустой header → None),
  `resolve_weapon_fire_seq(weapon_name, header) -> Option<i32>`
  (label-contains "shoot" → иначе `weapon_fire_seq_fallback` с проверкой
  границ), `weapon_fire_seq_fallback(name) -> Option<(idle, fire)>`:
  ak47/m4a1/mp5/p90/glock/usp (0,3); awp/deagle/scout (0,1); knife (0,3).
- `ClGame::weapon_attack_frame(buttons, header: Option<&StudioHeader>)
  -> WeaponAttackEvent`:
  - press-edge + `hud.has_weapon()` + header: idle := текущий weaponseq,
    weaponseq := fire, weaponstarttime/viewent_animtime/hud-зеркала := now
    (`game.time`), latched prev := старый seq (CL_WeaponAnim), бит
    `EF_MUZZLEFLASH` в `viewent_effects` → `Attack{fire_seq, idle_seq}`;
  - зажато: `Hold` (seq/время не трогаем — fire играет);
  - release-edge при attacking: weaponseq := запомненный idle (latched
    prev=fire), starttime := now, attacking/fire/muzzle сняты →
    `Release{to_idle_seq}`;
  - нет оружия/мертв/header=None → `NoWeapon`, fire не находится →
    `NoFireSeq`; `prev_buttons` обновляется в любом случае. Без оружия
    внешний `set_hud_weapon` посреди зажатия не ломает: при отпущенной
    кнопке attacking честно сбрасывается.
- Хендофф muzzle: `viewent_effects()` геттер + `clear_muzzleflash()`
  (интегратор после ELIGHT — как C гасит viewent-бит); `weapon_fire_seq()`,
  `weapon_attacking()` геттеры. `viewent_entity()` теперь также несёт
  `effects = viewent_effects` (поле ClEntity.effects) — рендер/интегратор
  видит бит прямо на сущности кадра.

### Тесты (`tests/hud_viewmodel.rs`, +4 → 10)

- `weapon_attack_edge_switches_to_shoot_and_back_to_idle` (synthetic header
  3 seq idle1/reload/shoot1): Idle→Attack{2,0} (seq/starttime/prevseq/
  muzzle-бит)→Hold (без перевзвода времени)→clear_muzzleflash→
  Release{0} (seq назад, prev=fire).
- `weapon_attack_no_weapon_and_no_header_are_noop`: пустое оружие,
  header=None, мёртв (health=0) — всё `NoWeapon`, seq не тронут,
  release без fire — `Idle`, не `Release`.
- `weapon_attack_fallback_table_when_no_shoot_label`: без "shoot" —
  ak47 fallback (0,3), unknown_gun → None, пустой header → None.
- `weapon_attack_real_v_ak47_fire_seq_is_shoot1` (только при CS16_DIR):
  лейблы настоящей модели сверены дословно, Attack fire=3, Release idle=0.

### Спека для интегратора W2-B019 (кадр, откуда брать buttons)

```rust
// buttons: usercmd после инпута и dll_create_move (живой client.dll мода
// пишет buttons в pfnCreateMove; без DLL — интегратор собирает из клавиш
// сам: IN_ATTACK при зажатой ЛКМ). pmove уже принимает тот же usercmd.
game.time = t;
let ev = game.weapon_attack_frame(ucmd.buttons, Some(&loaded_viewmodel.header));
// ev: Attack{fire_seq,idle_seq} | Hold | Release{to_idle_seq} | Idle | NoWeapon | NoFireSeq
// muzzle (предсказание viewent; серверный EF_MUZZLEFLASH/tempentity — авторитетнее):
if game.viewent_effects() & EF_MUZZLEFLASH != 0 {
    elight_at_attachment0(/* die=t+0.05, 255/180/64, r=100 как cl_frame.c:584 */);
    game.clear_muzzleflash();          // C гасит бит у viewent сам
}
let ce = game.setup_viewent_frame(vieworg, viewangles); // seq уже fire/idle из attack_frame
// ... draw_studio_entity как в спеке WEAPONS/HUD выше ...
```

Порядок кадров: `dll_create_move` (buttons готов) → `weapon_attack_frame`
→ `setup_viewent_frame`+draw → `CL_DrawHUD`. Смена оружия посреди зажатия —
`sset_hud_weapon` (перебивает seq; `weapon_attack_frame` при отпущенной
кнопке сбросит attacking). Живая DLL: её `CL_WeaponAnim`-вызовы идут через
`s​et_hud_weapon`-путь, edge-функцию тогда звать не надо (или звать с
`header=None` — будет NoWeapon-no-op, prev_buttons всё равно трекается).

### Проверка: `cargo test` GREEN по обоим

```
CARGO_TARGET_DIR=/tmp/opencode/rt-w2b018wpn cargo test   (без CS16_DIR)
  unit:            0 passed; 0 failed
  entity_render:   4 passed; 0 failed
  hud_viewmodel:  10 passed; 0 failed
  realization:     5 passed; 0 failed
  doc:             0 passed; 0 failed
CS16_DIR=/home/heratxd/Games/cs16 CARGO_TARGET_DIR=/tmp/opencode/rt-w2b018wpn cargo test
  unit:            0 passed; 0 failed
  entity_render:   4 passed; 0 failed
  hud_viewmodel:  10 passed; 0 failed (+реальный v_ak47: seqs idle1/shoot1 сверены, Attack fire=3 зелёный)
  realization:     5 passed; 0 failed
  doc:             0 passed; 0 failed
CARGO_TARGET_DIR=/tmp/opencode/rt-w3b023wpn cargo test
  unit:           33 passed; 0 failed
  doc:             0 passed; 0 failed
```

Baseline до правок: W2-B018 15 passed (0+4+6+5), W3-B023 33 passed.
После: W2-B018 19 passed (+4 weapon_attack), W3-B023 33 passed без изменений.
`target/` в батчах нет (CARGO_TARGET_DIR вынесен), `Cargo.lock` убран.
W2-B019 не тронут, коммитов нет.
