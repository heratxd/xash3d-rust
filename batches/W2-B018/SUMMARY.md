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
