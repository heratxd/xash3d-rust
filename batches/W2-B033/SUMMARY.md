# W2-B033 — `engine/client/vid_common.c` → Rust (standalone `w2_b033`)

Исходник: 1208 строк. Декларации: `gl_vidnt.h` (VID_*), `gl_local.h`
(glconfig/glstate/glwstate, GL_EXTCOUNT), `crtlib.h` (CVAR_*), `client.h` (MAX_IMAGES).

## Сделано (REAL, pure)

- **Таблица режимов**: `VIDMODES[25]` (10 обычных + 15 wide, порядок и desc как в C),
  `NUM_VIDMODES=25`, `vid_get_mode_string` (None вне диапазона), `vid_mode_at`,
  `describe_vid_mode` + `describe_vid_mode_cvar` (found -> индекс как f32, иначе
  `VID_NOMODE_F=-2.0`), `wide_screen_for_vid_mode`. Константы `VID_NOMODE(-2)`,
  `VID_AUTOMODE("-1"/-1)`, `VID_DEFAULTMODE(2)` = "960 x 720", `DISP_CHANGE_BADDUALVIEW`,
  `WINDOW_NAME`.
- **Cvar-спецификации `GL_InitCommands`**: `GL_CVAR_SPECS_PRE[55]` + `GL_CVAR_SPECS_VID[6]`
  (gamma 1.0 ARCHIVE, texgamma 2.2, vid_mode "-1" RENDERINFO, fullscreen,
  vid_displayfrequency, vid_highdpi и все gl_*/r_* с дефолтами/флагами/описаниями из C),
  `cvar_spec(name)`, `GL_INIT_COMMANDS` (r_info, texturelist). Флаги `CVAR_ARCHIVE/RENDERINFO/
  CHEAT/READ_ONLY/GLCONFIG` — биты из crtlib.h.
- **Командная строка**: `q_atoi` (C atoi-семантика), `get_command_line_integer_value`
  (нет/двойной/без следующего -> 0, поиск с индекса 1), `has_parm`,
  `parse_video_command_line(args, mobile)` -> `VideoCmdline{resize, fullscreen}`
  (`-fullscreen` приоритет над `-windowed`, mobile — no-op).
- **`R_CheckVBO` pure-ядро**: `check_vbo_defaults(max_units, renderer, mobile)` —
  `<3` юнитов -> disable; mobile: "VideoCore IV"/"vc4" (регистронезависимо, как `Q_stristr`)
  -> disable, dlightmode "0"; disable -> def "0"/flags 0. + `vbo_needs_archive_after`.
- **GL-состояние**: `GlConfig` (37 extension-байтов, строки, лимиты, биты цвета),
  `GlState`/`GlwState`, `gl_set_extension`/`gl_support` (bounds 0..37), `EXT_*` индексы 0..36,
  `GL_EXTCOUNT=37`, `MAX_TEXTURE_UNITS=32`, `gl_set_default_state` (textures=-1, targets=GL_NONE,
  identity=true, `max_texture_units_cached=-1`), `r_save_video_mode` (cvar_sets как данные;
  C-баг `vid_mode <= num_vidmodes` при 25 в Rust безопасно игнорируется — задокументировано).
- **`R_RenderInfo_f`**: `render_info_text(config, inputs)` — все строки/условные блоки
  (extensions при developer>=4, ARB/GLSL-блоки, `%.1f`/`%f` форматирование, захардкоженный
  `GAMMA: software`).
- **GL-ошибки**: `gl_error_name` (7 веток switch + UNKNOWN ERROR), `gl_check_for_errors`
  поверх трейта (disabled -> даже не читает ошибку).
- **Оркестрация поверх трейтов** (порядок вызовов как в C, проверяется моками):
  `gl_init_commands` (vidlatch -> PRE -> modified gl_swapInterval -> VID -> команды),
  `gl_remove_commands`, `gl_set_defaults` (вся последовательность pgl*/GL_* через `GlPlatform`,
  цикл отключения multitexture 31..1 с пропуском >= max_units), `r_init` (early-return,
  exec opengl.cfg, cmdline, DPI только windows, failure-путь remove+free+fallback),
  `r_shutdown` (цикл спрайтов с 1), `vid_check_changes` (levelshots/renderinfo ветки),
  `win_set_dpi_awareness` (shcore -> fallback user32, сообщения как в C).

## Stub / платформа (только трейты, реализации у интегратора)

- `GlPlatform` (22 метода pgl* из `GL_SetDefaults`), `CvarHost` (Cvar_Get/Cbuf/Cmd),
  `GlErrorPlatform` (pglGetError/Host_Error), `RInitPlatform` (19 шагов R_Init),
  `ShutdownPlatform`, `VidCheckPlatform`, `DpiPlatform` (Win32 LoadLibrary/GetProcAddress).
- **Не портировано**: ~350 деклараций function-pointer `pgl*` (строки 150–587) — чистые
  объявления OpenGL 1.1/ARB без тел; заменены трейтами выше. Глобальные `convar_t*`-указатели
  заменены таблицей спецификаций. `tr` (ref_globals_t) в файле только объявлен — не портирован.
- Прочие extern-вызовы (`GL_SelectTexture`, `R_SetTextureParameters`, `SCR_*`, `Mem_*` и т.д.)
  — методы соответствующих трейтов.

## NEEDS (интегратору)

- Dedup: `qboolean/byte/Glint/Gluint/Glboolean`, `MAX_TEXTURE_UNITS=32`, `MAX_IMAGES=256`,
  GL-константы (cap/ошибки), CVAR-флаги — слить с общими типами движка (помечены в коде).
- `GlwState.context: usize` заменить реальным SDL_GLContext/void*.
- Реализовать трейты на настоящем cvar-реестре, SDL-окне и pgl*-указателях; `host_error`
  в движке не возвращается (noreturn) — в Rust это должен отражать тип реализации.
- `r_shutdown`: вызывающий обнуляет срез спрайтов после вызова (C memset внутри).
- Backend-функции из gl_vidnt.h (`VID_SetMode`, `R_Init_OpenGL`, `GL_InitExtensions` и др.)
  живут в платформенных файлах — вне этого батча.

## Тесты

`cargo test`: **20 passed, 0 failed** (mode/config pure cases: таблица и границы,
describe/save, atoi, cmdline width/height/fullscreen/mobile, 61 cvar-спецификация,
порядок gl_init_commands, VBO-ветки, render_info, GL-ошибки, последовательность
gl_set_defaults, DPI-fallback, r_init/vid_check/r_shutdown на моках).
