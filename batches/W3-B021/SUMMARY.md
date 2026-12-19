# W3-B021

PASS 1 порт. Центральный cargo test: PASS (31 passed, 0 failed) — BATCH_TEST_REPORT2.md.

Порт `engine/client/gl_sprite.c` (Xash3D, sprite rendering) в standalone Rust.
PASS 1: ориентация/билборды, генерация квадов, выбор кадров (+интерполяция),
BBox/cull-гейты, glow-математика и парсинг `.spr` — настоящие (REAL),
возвращают вершины/решения.

## REALIZATION (поверх PASS 1)

Было: 7 `todo!()` в дефолтах двух трейтов (4 в `SpriteTextureBackend`,
3 в `SpriteGlRenderer`; в старом SUMMARY ошибочно значилось 3), 31 тест.
Стало: 0 `todo!()`/`panic!`/`unimplemented!` в `src/lib.rs` (grep пуст),
34 теста GREEN (`/tmp/opencode/real-w3b021`).

- `SpriteTextureBackend` (дефолты, сигнатуры сохранены):
  - `load_external_texture` → `0` (нейтрально: как отказ `GL_LoadTexture`,
    вызывающий `sprite_load_frame` сам уходит в обычную загрузку кадра);
  - `load_image` → `None` (нет декодера; вызывающий `load_map_sprite` → `Err(BadImage)`, как C при `!pix`);
  - `process_image` → настоящий RGBA nearest-neighbour ресемпл в `w`×`h`
    (C: `Image_Process(..., IMAGE_FORCE_RGBA|IMAGE_RESAMPLE)`), при невалидных
    размерах/коротком буфере — no-op;
  - `load_texture_internal` → через обязательный `load_texture(name, &img.buffer, w, h, flags)`.
  Обязательные методы (`load_texture`/`set_texture_type`/`free_texture`/
  `install_palette`/`file_exists`) по-прежнему реализует бэкенд интегратора.
- `SpriteGlRenderer`: дефолты `begin_sprite`/`draw_quad`/`finish_sprite` —
  нейтральные no-op (пустой `impl` больше не паникует).
- Новый конкретный `RealSpriteGl` (W3-B003 RealGl-стиль): подмножество
  OpenGL 1.x объявлено `extern "C"` + `#[link(name = "GL")]`, внешних крейтов
  нет; контекст не создаётся — вызовы в текущий контекст интегратора.
  `begin_sprite` — состояние по `SpriteGlPlan` как в `R_DrawSpriteModel`
  (alpha-test `GL_GREATER,0.0`, glow depth off, blend по rendermode,
  additive fog off, `GL_MODULATE`, cull-none → `GL_CULL_FACE(GL_NONE)`);
  `draw_quad` — как `R_DrawSpriteQuad` (`glColor4f` + `glBindTexture(GL_TEXTURE_2D)`
  + `glBegin(GL_QUADS)` + 4×(`glTexCoord2f`,`glVertex3fv`) + `glEnd`;
  lightmap-пасс — `DepthMask(true)`/`AlphaFunc(GL_GEQUAL,0.5)`/`GL_EQUAL`/
  `BlendFunc(GL_ZERO,GL_SRC_COLOR)`/`DepthMask(false)` при `draw_trans`);
  `finish_sprite` — `GL_FRONT`, depth/alpha/blend restore, `GL_LEQUAL`,
  `GL_REPLACE`, `glColor4ub(255,255,255,255)`, fog при `fog_enabled && !draw_trans`.
  Режимы: `RealSpriteGl::new()` (Real, вызовы в libGL + зеркальный лог команд)
  и `RealSpriteGl::recording()` (только лог `commands: Vec<SpriteGlCommand>` —
  тесты без GL-контекста). Плюс `get_error()`/`is_real()`, поля
  `draw_trans`/`fog_enabled` (C: `glState.drawTrans`/`RI.fogEnabled`).
  Линковка проверена: `ldd` тест-бинаря → `libGL.so.1`, `nm` → `U glBegin` и др.
- `#![forbid(unsafe_code)]` снят: unsafe ограничен FFI-диспетчером `RealSpriteGl`.
- Тесты (+3): нейтральные/настоящие дефолты текстурного трейта + пустой
  `SpriteGlRenderer`; точная Recording-последовательность glow-плана;
  lightmap-пасс/`draw_trans`/fog. Все прежние тесты и публичный API сохранены.

## API

- pub fn: 49 + методы `RealSpriteGl::{new, recording, is_real, get_error}`
- pub типов: 39 (было 35; + `GlEnum`, `SpriteGlCommand`, `SpriteGlMode`, `RealSpriteGl`)
- pub const: 54 (было 33; +21 GL-константа)
- todo!() в коде: 0 (было 7 в 2 трейтах)

NEEDS: dedup локальных типов с остальными батчами при интеграции (помечены в коде);
движковые зависимости загрузки текстур — за трейтами; Real-режим требует
текущего GL-контекста интегратора.

## ENTITY RENDER (2026-12-19, аудит для W2-B018→W3-B021)

Проверка входа: `draw_sprite_model(ent: &SpriteEntityState, handle, latched, ctx)`
уже принимает entity-лист-ввод (`origin/angles/frame/framerate/scale/
renderamt/rendercolor/rendermode/renderfx/effects/aiment/movetype/body`).
Адаптер из W2-B018 (`ClEntity::to_sprite_entity_state()` → `SpriteLite`,
`scale<=0 → 1.0`, `effects i32→u32`, +modelindex) живёт в W2-B018;
настоящий `SpriteEntityState` собирается конструктором полей вызывающим
(1:1, тест `sprite_synth_entity_quad_offset_by_origin` в
W2-B018/tests/entity_render.rs: квад смещён ровно на origin).

Тесты: прежние зелёные (34 passed, 0 failed) до и после; правок в W3-B021
не потребовалось.

Интегратору (W2-B019): каждый кадр на спрайт-сущность —
`ClEntity::to_sprite_entity_state()` → `w3_b021::draw_sprite_model(...)` →
`emit_sprite_quads(&r, gl)`.
