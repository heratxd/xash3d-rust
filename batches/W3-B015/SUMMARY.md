# W3-B015 fix pass (gl_rmain.c) — SUMMARY

Source of truth: `xash3d/engine/client/gl_rmain.c` (+ `gl_rmath.c` for matrices).
Central report before fix: `BATCH_TEST_REPORT3.md` — 14 passed / 5 failed (FAIL).
After fix: `cargo test` GREEN — **19 passed / 0 failed / 0 ignored** (lib 19, doc 0).

All 5 failures were test/mock errors contradicting C; production code matched C
in every case and was left unchanged. Only `src/lib.rs` test module / `Mock`
were edited (plus this file). Each test fix is documented inline at the assert.

## Per-failure verdicts (vs C)

1. `begin_and_end_frame` — panic `todo!("pglClear(GL_COLOR_BUFFER_BIT)")` at
   trait default. Code correct: C `R_BeginFrame` (gl_rmain.c:1236-1239) calls
   `pglClear(GL_COLOR_BUFFER_BIT)` when `gl_clear||gl_overview`, clearScene, not
   cinematic; `begin_frame` mirrors it. Test `Mock` lacked overrides for
   `clear_color_buffer`, `draw_buffer_back`, `set_texture_parameters`,
   `update_swap_interval`, so the trait `todo!()` fired. Fix: Mock implements
   those four hooks; test asserts `clear_color_buf` logged.
2. `projection_and_modelview_matrices` — `approx(om[0][0], 1.0)` failed (0.5).
   C `Matrix4x4_CreateOrtho` (gl_rmath.c:125): `[0][0]=2/(xRight-xLeft)`;
   test range -2..2 gives 0.5. Test expected 1.0 — contradicts C. Also locked
   the C quirk: `R_SetupProjectionMatrix` (gl_rmain.c:635) passes
   `(xTop, xBottom)` into CreateOrtho's `(yBottom, yTop)` params, hence
   `[1][1]=2/(xBottom-xTop)=-1.0`; Rust `setup_projection_matrix` already
   mirrors that call order. Fix: expect 0.5 / -1.0 (`[2][2]=-0.2` unchanged).
3. `recursive_water_texture_search` — expected fog from an appended empty
   leaf. C leaf branch (gl_rmain.c:937-960): non-liquid `contents<0` returns
   NULL immediately; parent climb happens only for internal nodes
   (`contents>=0`, `:976-981`). Production matches. Fix: assert empty leaf ->
   None; then set node 3 internal (contents 0) and assert upward search -> fog.
4. `render_frame_sequencing_and_entity_draw_order` — asserted
   `solid_entities.len()==2`, contradicting C and the following asserts in the
   same test. C `R_AddEntity`/`R_StaticEntity` (gl_rmain.c:60-84, 441-451):
   opaque static brush (normal mode, no origin/angles) goes to the static
   list. Fix: solid len 1, static len 1 (studio solid, brush static).
5. `add_entity_rejections_and_capacity` — asserted `client_ents_stat==0`
   after passing `ET_FRAGMENTED`. C `R_AddEntity` (gl_rmain.c:424-427) sets
   `entityType` and increments `c_client_ents` when `ET_FRAGMENTED`, before
   the follow check. Fix: expect 1.

## Counts

- Before: 14 passed, 5 failed.
- After: 19 passed, 0 failed, 0 ignored. Production code: 0 changes.

## REALIZATION (W3-B015b): neutral trait defaults + GL FFI subset

Только `src/lib.rs` (+ этот SUMMARY); публичный API и все 19 прежних
тестов сохранены без изменений ассертов (поправлен только комментарий
про старый stub в `begin_and_end_frame` и снят `= 0` у `blend` в
`compute_fx_blend` — все ветки присваивают его до чтения, поведение то же).

Было (проверено по диску, не по старому отчёту «3 todo»):
- `grep -c 'todo!' src/lib.rs` = 58 строк: 55 кодовых тел
  (`RenderHost` ×53 + `MemHooks` ×2) + 3 упоминания в комментах.
- Любой пустой `impl RenderHost` падал на первом же GL/scene-хуке кадра
  (`render_frame`/`begin_frame`/`clear`/...), хотя сама
  view/scene-последовательность (`setup_frame`/`setup_gl`/`render_scene`/
  `render_frame`, сортировки, fog, матрицы) в `Renderer` уже настоящая.

Стало:
- Все дефолты `RenderHost`/`MemHooks` нейтральные (W3-B003 style):
  void-хуки — no-op; `get_error` = `GL_NO_ERROR` (как было, C-циклы
  `while (pglGetError() != GL_NO_ERROR)` не крутятся вхолостую);
  `point_in_leaf` = пустой лист `{id:0, CONTENTS_EMPTY}`;
  `get_water_entity` = `None`; `random_long(lo,hi)` = `lo`
  (детерминированная нижняя граница); `load_texture` = `0`;
  `gl_render_frame_override` = `None`, `cubemap_view_override` = `false`
  (как были); `MemHooks::mem_alloc` = `0`, `mem_free` — no-op.
  Единственное исключение — `host_error`: дефолт `panic!("Host_Error: …")`,
  потому что C `Host_Error` не возвращается, а канала возврата у хука нет;
  хосты с восстановлением переопределяют его (как `RecordingRenderHost`).
- `RealGlHost` — GL FFI-подмножество в стиле W3-B003: `#[link(name="GL")]`
  без внешних крейтов, 21 extern-символ, реализуются все 23 GL-метода
  `RenderHost` 1:1 в C-вызовы текущего контекста (контекст крейт НЕ
  создаёт): `glClearColor/glClear/glDepthFunc(GL_LEQUAL)/glDepthRange(f64)/
  glViewport/glMatrixMode(PROJECTION|MODELVIEW)/glLoadMatrixf/glClipPlane/
  glEnable|glDisable(GL_CLIP_PLANE0,GL_BLEND,GL_ALPHA_TEST,GL_CULL_FACE,GL_FOG)/
  glFrontFace(CW|CCW по gl_backend.c GL_FrontFace)/glCullFace(GL_FRONT)/
  glColor4f/glDepthMask/glFogi|glFogf|glFogfv|glHint (R_DrawFog: EXP)/
  glGetError/glFinish/glDrawBuffer(GL_BACK)`. Добавлены недостающие
  GL-константы (`GL_FRONT/BACK/CW/CCW/FOG*/…`, сверены с /usr/include/GL/gl.h)
  и чистый хелпер `mat4_to_array_float_gl` (gl_rmath.c
  `Matrix4x4_ToArrayFloatGL`, транспонирование в column-major перед
  `glLoadMatrixf`, как C `GL_LoadMatrix`). `swap_buffers` остаётся
  нейтральным no-op: свап требует window/platform-хэндл интегратора,
  GL FFI его не имеет (NEEDS platform swap, не stub).
- `RecordingRenderHost` — записывающий хост (аналог `RecordingGl`):
  каждый хук пишет C-имя в `log` (`count()`/`pos()`), настраиваемые
  возвраты `leaf/water_entity/random_value`(кламп в `[lo,hi]`)/
  `texture_id/error`, `host_error` копит в `errors` вместо паники;
  `MemHooks` для него тоже записан. Sequencing `Renderer` тестируется
  через него без GPU.

Счёт: `grep 'todo!' src/lib.rs` = 0; GL-хуки: 23 real FFI в `RealGlHost`
(+ нейтральный no-op дефолт в trait) / scene-хуки: neutral defaults +
owned-последовательность настоящая, реализация подсистем — у интегратора
через override (как в C: другие gl_*.c файлы).

Проверка: `cargo test` с `CARGO_TARGET_DIR=/tmp/opencode/real-w3b015b` —
**24 passed; 0 failed; 0 ignored; 0 warnings** (19 прежних + 5 новых:
`neutral_defaults_run_full_frame_without_panic` — пустой impl вызывает
все хуки и прогоняет `render_frame+begin_frame+end_frame` без паник с
нейтральными возвратами; `host_error_default_panics_like_c`;
`recording_host_sequencing_and_returns` — точный порядок
backend→push_dlights→…→draw_world→water→backend_end через
`RecordingRenderHost`; `mat4_to_array_float_gl_transposes_and_roundtrips`;
`real_gl_symbols_linked_without_context` — адреса 21 extern-fn
не-нулевые, GL-вызовов без контекста не делается). Тестовый бинарь
линкуется с `libGL.so.1` (проверено `ldd`).
