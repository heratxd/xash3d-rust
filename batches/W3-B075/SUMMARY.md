# W3-B075 — vid_android.c → Rust (PASS 1)

Source: `xash3d/engine/platform/android/vid_android.c` (390 lines)
Crate: `batches/W3-B075/` (`w3_b075`, edition 2021, zero deps, `src/lib.rs`)

## REALIZATION (PASS W3-B075)

Before: 15 методов трейта `AndroidPlatform` с `todo!()`-дефолтами
(18 вхождений `todo!()` в файле с комментариями), `TodoPlatform` —
паникующий стаб, 15 тестов (1 — `should_panic` на стабе).
After: 0 `todo!()`/`unimplemented!()` в `src/` (проверено grep);
конкретный `AndroidEglPlatform` (алиас `RealAndroidPlatform`);
18 тестов, все зелёные на desktop.

### Per-method disposition (15 методов трейта)

Дефолты трейта у всех 15 — нейтральные inert-ответы без паники:
`screen_res -> (0,0)`, сеттеры — no-op, `get_proc_address -> None`,
`get_string -> ""`, `get_integerv -> 0`, `get_floatv -> 0.0`.
`TodoPlatform` (имя сохранено) = пустой impl на этих дефолтах.

`AndroidEglPlatform`, колонки: **Android** (`#[cfg(target_os="android")]`,
реальные вызовы) / **desktop** (stateful, без вызовов, гейтинг как в C):

| метод | Android | desktop |
|---|---|---|
| `screen_res` | `Android_GetScreenRes(&w,&h)` (android_nosdl.c:813, jni.width/height), кэш | возвращает `cached_screen` (`set/with_screen_res`) |
| `set_title` | `Android_SetTitle(CString)` (android_nosdl.c:1008, JNI) + запись поля | только запись `title` |
| `set_icon` | `Android_SetIcon(CString)` (android_nosdl.c:1018, JNI) + запись поля | только запись `icon_path` |
| `swap_interval` | `Android_SwapInterval(i)` (android_nosdl.c:995; внутри гейт `negl.valid` → `eglSwapInterval`) + запись | запись `last_swap_interval` |
| `init_gl` | `Android_InitGL() -> c_int` (android_nosdl.c:884), `gl_initialized = ok != 0` | `gl_initialized = true` |
| `shutdown_gl` | `Android_ShutdownGL()` (android_nosdl.c:910), флаг сброшен | флаг сброшен |
| `nano_gl_init` | `nanoGL_Init()`, флаг взведён | флаг взведён |
| `nano_gl_destroy` | `nanoGL_Destroy()`, флаг сброшен | флаг сброшен |
| `get_proc_address` | `nanoGL_GetProcAddress(name)` (vid_android.c:44), fallback `eglGetProcAddress` (libEGL) | `None` |
| `get_string` | гейт `eglGetCurrentContext() != EGL_NO_CONTEXT`, `glGetString` через `eglGetProcAddress`, pname 0x1F00–0x1F03 | гейт `nano_initialized`, иначе configured-строки / `""` |
| `get_integerv` | тот же гейт, `glGetIntegerv` через `eglGetProcAddress` | гейт, иначе configured-значения / `0` |
| `get_floatv` | тот же гейт, `glGetFloatv` через `eglGetProcAddress` | гейт, иначе configured-значения / `0.0` |
| `build_gamma_table` | запись `gamma` (256-entry таблица — engine `BuildGammaTable`, не этот бэкенд) | запись `gamma` |
| `cvar_set_float` | запись в `cvar_floats` | запись в `cvar_floats` |
| `scr_vid_init` | счётчик `scr_vid_init_calls` (тело — engine `SCR_VidInit`) | счётчик |

Свободные функции (`gl_init_extensions`, `r_change_display_settings*`,
`r_init/free_open_gl`, extension-gating и пр.) — без изменений, уже
реальная логика PASS 1; теперь гоняются и сквозь конкретный
`AndroidEglPlatform` на desktop (новые тесты ниже).

### FFI / evidence

- EGL: `#[cfg(target_os="android")] #[link(name="EGL")] extern "C"` —
  только используемые `eglGetProcAddress`, `eglGetCurrentContext`.
  В C тот же класс вызовов: android_nosdl.c включает `<EGL/egl.h>` и
  зовёт `eglGetCurrentDisplay/eglGetCurrentSurface/eglSwapBuffers/
  eglSwapInterval` напрямую.
- Host-символы (без `#[link]`, как C-объект): `Android_*` объявлены в
  android-main.h:31-43, определены в android_nosdl.c:813/884/910/995/
  1008/1018 как тонкие JNI-вызовы в Java Activity; `nanoGL_Init/Destroy/
  GetProcAddress` — из `<GL/nanogl.h>` (vid_android.c:23), в libEGL/
  libandroid их нет. Объявлены `extern "C"` только под
  `cfg(target_os="android")` — при интеграции символы даёт хост-движок,
  как в C.
- **ANativeWindow: стабов нет и не добавлено** — в C-бэкенде символов
  ANativeWindow нет вообще (grep по `engine/platform/android`: 0 hits);
  поверхность/surface и размер принадлежат Java Activity (JNI),
  `negl.surface` берётся из текущего EGL-контекста Java. Стабить
  несуществующие вызовы нечего.
- Pname-константы сверены с GLES2-хедерами: `GL_VENDOR 0x1F00`,
  `GL_RENDERER 0x1F01`, `GL_VERSION 0x1F02`, `GL_EXTENSIONS 0x1F03`,
  `GL_MAX_TEXTURE_SIZE 0x0D33`, `GL_MAX_VERTEX_ATTRIBS 0x8869`,
  `GL_MAX_CUBE_MAP_TEXTURE_SIZE 0x851C`, `GL_MAX_TEXTURE_UNITS_ARB
  0x84E2`, `GL_MAX_VERTEX_UNIFORM_COMPONENTS_ARB 0x8B4A`,
  `GL_MAX_TEXTURE_MAX_ANISOTROPY_EXT 0x84FF`,
  `GL_MAX_TEXTURE_LOD_BIAS_EXT 0x84FD` (хелперы `gl_string_kind_pname`/
  `gl_pname_value`, покрыты тестом).

### Проверка

```
CARGO_TARGET_DIR=/tmp/opencode/real-w3b075 cargo test
  → 18 passed; 0 failed (было 15; +3 новых: inert-дефолты трейта,
    pname-константы, concrete desktop state/gating + drive через
    r_init/fast/free; тест should_panic заменён на inert-neutral,
    сигнатуры и остальные 14 тестов PASS 1 сохранены как есть)
CARGO_TARGET_DIR=/tmp/opencode/real-w3b075-android cargo check --target aarch64-linux-android
  → Finished (android-ветка с реальными extern-вызовами компилируется)
CARGO_TARGET_DIR=/tmp/opencode/real-w3b075-android cargo check --tests --target aarch64-linux-android
  → Finished
```

Линковка android тест-бинаря не делалась: нужен NDK-линкер и
хост-символы движка (`Android_*`/`nanoGL_*`); `cargo check` по
rlib доказывает компиляцию cfg-ветки. Артефакты только в
`/tmp/opencode/real-w3b075*`, в крейт `target/` не создан.

## Реализовано (REAL)

Чистая mode/state-логика, тестируется через фейковый `AndroidPlatform`:

- `Rserr` (`rserr_ok/invalid_fullscreen/invalid_mode/unknown`, коды 0–3)
- `ExtensionSet`/`ExtId` (31 расширение, `set`/`support`/`clear`)
- `gl_check_extension` — disabled-cvar / global-off (кроме `GL_OPENGL_110`) /
  vendor-имя не в extensions-string / enabled; безопасная проверка `name[2]/[3]=='_'`
- `compute_gl_init` — ядро `GL_InitExtensions`: все дефолты расширений,
  cubemap/anisotropy/NPOT/lodbias/depth-texture гейты, fallback
  `max_2d_texture_size<=0 → 256`, кламп анизотропии, cvar-записи
  (`gl_max_texture_size`, `gl_anisotropy` в формате `%f`, `gl_allow_mirrors=0` RO),
  `framecount=visframecount=1`
- `gl_init_extensions<P>` — тянет строки/лимиты через трейт (cube/aniso/lodbias
  запрашиваются только при predicted-support)
- `gl_update_swap_interval` — только при `modified`, сбрасывает флаг
- Контекст-константы: `gl_create_context=true` (после `nano_gl_init`),
  `gl_update_context=true`, `gl_delete_context=false` (`#if 0` блок мёртв),
  `gl_context_error`/`gl_setup_attributes` — пустые
- `vid_enumerate_instances=1`, `vid_create_window=true`,
  `vid_set_screen_resolution=false`, `vid_restore_screen_resolution` пустая
- `vid_destroy_window` — сброс `full_screen`
- `r_change_display_settings_fast` — cvars width/height, центр `w/2,h/2`,
  `wide_screen=true`, вызов `scr_vid_init`
- `r_change_display_settings` — запрос игнорируется, размер всегда из
  `screen_res()` (Android_GetScreenRes), `saved_mode`, центр, всегда `Ok`
- `vid_set_mode`, `vid_startup_gamma`, `build_icon_path` (`%s/%s%s`),
  `icon_search_usable` (не pack и не wad)
- `r_init_open_gl` — иконка только для loose-файла, title, gamma, init_gl,
  `vid_set_mode`
- `r_free_open_gl` — delete/destroy, clear расширений, `initialized=false`
- dedup-кандидаты помечены в коде: `Rserr`, `GlConfig`, `WindowState`,
  `ExtensionSet`/`ExtId`, `SwapIntervalVar`, `IconSearch`, `CvarSet`

## Заглушки (STUB) — superseded REALIZATION-проходом выше

- Трейт `AndroidPlatform` (дефолты `todo!()`): `screen_res`, `set_title`,
  `set_icon`, `swap_interval`, `init_gl`, `shutdown_gl`, `nano_gl_init`,
  `nano_gl_destroy`, `get_proc_address`, `get_string`, `get_integerv`,
  `get_floatv`, `build_gamma_table`, `cvar_set_float`, `scr_vid_init`
  — все 15 заменены нейтральными дефолтами + конкретным
  `AndroidEglPlatform` (см. REALIZATION, per-method таблица).
- `TodoPlatform` — пустая реализация трейта (все вызовы падали в `todo!()`)
  — теперь inert-neutral, без паник.
- `gl_get_proc_address` делегирует в трейт; лог `MsgDev(D_ERROR)` опущен

## NEEDS

- ~~FFI-биндиг ANativeWindow/EGL/nanoGL под `AndroidPlatform`~~ — сделан
  в REALIZATION (EGL + host `Android_*`/nanoGL; ANativeWindow в C нет).
- Единый внешний `rserr_t`/`glConfig`/`glState` (dedup с другими бэкендами)
- `GL_CheckExtension`: per-extension cvar-имена (`gl_texture_cubemap` и т.д.)
  сейчас свёрнуты в булев `cvar_enabled`; `R_SaveVideoMode` моделируется полем
  `saved_mode`
- Проверка: `cargo test` — за оркестратором (PASS 1, файлы только)
