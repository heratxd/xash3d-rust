# W2-B025

PASS 1 порт. Центральный cargo test: PASS (15 passed, 0 failed) — BATCH_TEST_REPORT2.md.

W2-B025 — порт `xash3d/engine/client/cl_tent.c` (+ `cl_tent.h`): temp-entity эффекты, динамический свет, декали, efrags, lightstyles и парсер `CL_ParseTempEntity` (TE_* сообщения).  Чистая логика (пул тентов, пресеты эффектов, траекторная математика, время жизни, выбор dlight, парсинг TE-сообщений) — реальная. Engine/render/sound/particles/beams — 

## API
- pub fn: 110 — active_count, add_temp_ents, alloc_dlight, alloc_efrag, alloc_elight, alloc_light_index, angle_forward, apply_temp_entity, attach_tent_to_player, blood_sprite, bounce_sound, bound_f, bound_i, break_model, breakmodel_count, bubble_die_time, bubble_trail, bubbles, bubbletrail_die_time, check_overflow, clear_dlights, clear_effects, clear_efrags, clear_lightstyles, clear_tempents, decal_index, decal_index_from_name, decal_remove_all, decal_shoot, decay_lights, decay_radius, default_sprite, explosion, explosion_lights, fire_custom_decal
- pub типов: 18 — BeamSpawn, Byte, Dlight, EntRng, EntState, LcgRng, LightStyle, ModelKind, MsgReader, ParseTeError, ParseTeResult, Rgb, TeMsg, TempEnt, TempEntWorld, TentHost, TraceResult, Vec3
- pub const: 152
- todo!() в коде: 0

NEEDS: dedup локальных типов с остальными батчами при интеграции (помечены в коде); движковые зависимости — за трейтами.
