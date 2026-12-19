# W3-B038

PASS 1 порт. Центральный cargo test: PASS (36 passed, 0 failed) — BATCH_TEST_REPORT2.md.

Port of `xash3d/engine/client/vgui/vgui_draw.c` (777 lines) + `vgui_draw.h` (41 lines) — batch W3-B038.  Faithful: texture registry (`g_textures`/`g_textureId`/`g_iBoundTexture`), setup-drawing state prep (text/rect/image), quad vertex prep with scr/scrInfo scaling, mouse-pos scaling, the 256-entry virtual-key translation table (incl. the `K_KP_SLA

## API
- pub fn: 52 — bind_texture, classify_key_event, create_texture, create_texture_desc, cursor_select, cursor_visible, draw_init, draw_quad, draw_shutdown, enable_texture, from_i32, generate_texture, get_color, get_color_checked, get_mouse_pos, get_panel, get_texture_sizes, gl_color, init_cursors, init_key_translation_table, is_active, is_in_game, key_event, map_key, map_key_raw, mouse_move, new, normalize_startup_size, paint, quad_vertices, resolve_vgui_loader, run_frame, scale_factors, scale_pos, scales
- pub типов: 20 — AlphaFunc, DefaultCursor, GlBackend, GlCap, KeyAction, KeyCode, KeyEventOutcome, LibraryLoader, MouseAction, MouseCode, PixelFormat, PlatformBackend, QuadVertex, RgbImageDesc, SetupState, SystemCursorKind, VGuiDraw, VPoint, VguiError, VguiSupportBackend
- pub const: 63
- todo!() в коде: 0 (REALIZATION, см. ниже)

NEEDS: dedup локальных типов с остальными батчами при интеграции (помечены в коде); движковые зависимости — за трейтами.

## REALIZATION (W3-B038)

Было: 36 passed; все 4 трейта (`GlBackend`, `PlatformBackend`,
`VguiSupportBackend`, `LibraryLoader`) — дефолтные методы `todo!()`.

Стало: 38 passed, 0 failed (`/tmp/opencode/real-w3b038/cargo-test.log`),
`todo!` в `src/lib.rs` — 0. API и старые тесты сохранены (+2 новых теста).
Повторная проверка (W3-B038b): `cargo test` GREEN, 38 passed/0 failed,
лог `/tmp/opencode/real-w3b038b/cargo-test.log`; md5 `src/lib.rs`
(1438f4fa…) до/после теста неизменен — правок поверх готовой реализации
не вносилось.

- Все трейты: нейтральные дефолты вместо паник — no-op, где уместно
  0 / (0,0) / false / None / пустая строка; `utf_process_char_force` —
  identity (вызывающий гейтит через `utf8_enabled`, как в C).
- `NullGlBackend`/`NullPlatformBackend`/`NullVguiSupportBackend`/
  `NullLibraryLoader` — публичные пустые impl'ы на этих дефолтах.
- `RealGl` поверх `GlBackend` — конкретное FFI-подмножество libGL
  (`#[link(name="GL")]`, стиль W3-B003): `glEnable/glDisable` по
  `gl_cap_enum(GlCap)`, `glBlendFunc(SRC_ALPHA, ONE_MINUS_SRC_ALPHA)`,
  `glAlphaFunc(GREATER, r)`, `glTexEnvi(TEXTURE_ENV, TEXTURE_ENV_MODE,
  MODULATE)`, `glColor4ub`, `glBegin(GL_QUADS)/glTexCoord2f/glVertex2f/
  glEnd`, `glBindTexture(GL_TEXTURE_2D, tex)`, `glTexSubImage2D` на
  связанную текстуру (как в C после `VGUI_BindTexture`),
  `glGetTexLevelParameteriv` для `texture_sizes` (с восстановлением
  прежнего биндинга). Движковая обвязка заменена прямым GL:
  `load_texture_internal` = glGenTextures + glTexImage2D (NULL-пиксели —
  `RgbImageDesc` буфера не несёт; NEAREST/LINEAR по `TF_NEAREST`),
  реестр имя->tex внутри RealGl для `free_image`, `set_texture_type_vgui`
  ведёт внутренний реестр TEX_VGUI (GL-аналога нет). Гарды tex<=0 /
  w,h<=0 / неизвестное имя — без GL-вызовов.
- Text/rect prep-математика (`gl_color` инверсия альфы, SetupState
  rect-vs-text/image, `quad_vertices` со скейлами) была настоящей и не
  менялась; теперь и весь GL-путь через MockGl/NullGl/RealGl проходим
  без паник.
