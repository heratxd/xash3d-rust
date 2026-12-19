# W2-B063

PASS 1 порт. Центральный cargo test: PASS (0 passed, 0 failed) — BATCH_TEST_REPORT2.md.

Порт `xash3d/engine/server/server.h` (718 строк) — серверное состояние движка.  Перенесено точно: - все 11 собственных структур заголовка (`server_log_t`, `sv_baselines_t`,   `sv_consistency_t`, `sv_static_entity_t`, `server_t`, `client_frame_t`,   `sv_client_t`, `challenge_t`, `sv_user_message_t`, `sv_pushed_t`,   `sv_interp_t`, `svgame_static_t`,

## API
- pub fn: 166 — Log_Close, Log_InitCvars, Log_Open, Log_PrintServerVars, Log_Printf, Master_Add, Master_Heartbeat, Master_Packet, SV_ActivateServer, SV_AddToMaster, SV_AllocEdict, SV_AllocPrivateData, SV_AllocString, SV_AngleMod, SV_BaselineForEntity, SV_BroadcastCommand, SV_BroadcastPrintf, SV_BuildClientFrame, SV_CalcPacketLoss, SV_CalcPing, SV_CanPushed, SV_ChangeLevel, SV_CheckAllEnts, SV_CheckBottom, SV_CheckID, SV_CheckIP, SV_CheckVelocity, SV_CheckWater, SV_ClassName, SV_ClearCustomizationList, SV_ClearPhysEnts, SV_ClearSaveDir, SV_ClearWorld, SV_ClientById, SV_ClientByName
- pub типов: 61 — FORCE_TYPE, SAVERESTOREDATA, Vec3, areanode_t, byte, challenge_t, cl_state_t, client_frame_t, clientdata_s, color24, convar_t, customization_s, cvar_s, cvar_t, edict_t, entity_state_s, event_args_s, event_state_s, file_t, globalvars_t, integer64, lightstyle_s, mnode_t, model_t, movevars_s, msurface_t, netadr_s, netadr_t, netadrtype_t, netchan_s, physics_interface_s, playermove_t, qboolean, resource_s, resourcelist_s
- pub const: 36
- todo!() в коде: 0

NEEDS: dedup локальных типов с остальными батчами при интеграции (помечены в коде); движковые зависимости — за трейтами.

## DEDUP wave1G

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`).

- **Заменено (8 имён + 2 константы)**: `byte` (`u8`), `word` (`u16`), `vec_t` (`f32`), `integer64` (`u64`), `string_t` (`i32`) — тождественны канону; `Vec3` (`#[repr(C)] {x,y,z: f32}`; локальные `ZERO`/`new`/обе `From<[f32;3]>` идентичны канону и удалены, канон также добавляет `Index`/`IndexMut`), `vec3_t = Vec3`; `qboolean` — локальный enum `False=0`/`True=1` (4 Б, `Default=False`, `From<bool>`/`From<qboolean> for bool` в каноне), `#[repr(i32)]` нормализован к каноническому `#[repr(C)]` (размер прежний, 4 Б); `FALSE`/`TRUE` — `QFALSE`/`QTRUE` под исходными именами. Локальные определения/impl'ы удалены → `pub use xtypes::{byte, integer64, qboolean, string_t, vec_t, word, Vec3, vec3_t, QFALSE as FALSE, QTRUE as TRUE};`
- **Оставлено локально (1)**: `color24` — именованная struct `{r,g,b: byte}` (`#[repr(C)]`, поле `sv_static_entity_t.rendercolor`) против плоского канонического `color24 = [u8; 3]`. (`string = [i8; MAX_STRING]` в каноне отсутствует — локально, вне волны.)
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup1G-W2-B063 cargo test`): unit `test result: ok. 0 passed; 0 failed; 0 ignored`, doc-tests `0 passed` — как в baseline (26 прежних rustdoc-warning про макросы не изменились).
- Артефакты: локального `target/` нет (цель в `/tmp`).
