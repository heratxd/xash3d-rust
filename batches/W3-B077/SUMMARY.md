# W3-B077 — platform/sdl/gl_sdl.c (1005 строк)

SDL GL-бэкенд: загрузка GL-функций по `dllfunc_t`-таблицам, проверка
расширений, `GL_SetupAttributes`, инициализация расширений (BigGL/GLES),
жизненный цикл GL-контекста SDL.

## API готово (реально, `src/lib.rs`)

- Таблицы 1-в-1: `OPENGL_110_FUNCS` (116) + ещё 17 таблиц
  (point/drawrange×2/debug/sgis-multi/multi×7 дубль `glClientActiveTextureARB`
  сохранён/cva/texture3D/ATI-stencil/GL2-stencil/twoside/blend/shader-objects×45/
  vertex-shader×6/VBO×8/occlusion×8/texture-compression) — итого 218 записей;
  `DllFunc { name, slot }`, `GL_CALL_EX`-алиасы как `slot`.
- Константы: `SAFE_NO..SAFE_DONTCARE`, индексы расширений
  `GL_OPENGL_110..GL_EXTCOUNT=37` (помечены `dedup:`), `D_*`,
  `NV_OPTIMUS_ENABLEMENT`/`AMD_POWERXPRESS_*`.
- `gl_setup_attributes_plan` — чистая логика оригинала планом событий:
  хинты не-Windows, GLES-профиль/версии (nanoGL 1.1, WES/REGAL 2.0),
  `-gldebug`+`developer>=1` (не static), ранний выход `safe>4 -> -1`
  после `DOUBLEBUFFER`, `safe>=1` accel, глубина 24/8, RGB(A) по bpp
  (32/24→8, иначе 5/6/5), `safe>=4` без stencil/MSAA, MSAA только 2/4/8/16.
  `gl_setup_attributes` исполняет план через трейты, мутирует `safe/extended`.
- `gl_check_extension` — cvar-disable (+`gl_extensions=0` кроме базы),
  проверка строки только при `_` на поз. 2/3 имени, очистка слотов,
  предсказание `true`, падение при любом отсутствующем proc, enabled/failed.
- `gl_debug_output` — пороги/формат по типам (`ERROR<3`, `DEPRECATED/UNDEFINED<2`,
  `PORTABILITY/PERF<5` молчат, `OTHER<=5` молчит; уровни — `D_*`).
- `gl_init_extensions_big_gl`/`_gles`/`gl_init_extensions` — полные
  последовательности оригинала: фолбэки (draw-range EXT, SGIS-multitexture→2,
  SGI-CVA, SGIS-clamp, ATI-stencil), bogus `MAX_3D<32`→off, алиас-слот
  `glDrawRangeElementsEXT`, прямоугольные текстуры NV>EXT, debug-установка
  по порогам `developer`, GLES-перебивка юнитов в 4 и `gl_allow_mirrors=0`;
  пост-обработка: max2d fallback 256, NPOT-off без `SGIS_MIPMAPS`,
  `IL_DDS_HARDWARE`, `gdi`→`gl_finish`, `initialized`, кадры `=1`.
- Контекст: `gl_create_context` (сумма RGB, `stencilEnabled`, MSAA, провал →
  `gl_delete_context` = `false`), `gl_update_context`, `gl_delete_context`,
  `gl_update_swap_interval` (modified-флаг, лог при ошибке),
  `r_init_open_gl` (`-safegl` через `atoi_c`+кламп, диапазон safe, load lib),
  `r_free_open_gl` (порядок сноса, очистка расширений).
- Фейки для тестов: `FakeSdlGlBackend`/`FakeGlBackend`/`FakeEngineHost`
  (запись hint/attr/proc/слотов/контекстов/логов/cvar); тестов всего
  18 (13 исходных + 5 realization, см. ниже).

## REALIZATION (бывшие стабы — теперь реальный FFI)

До realization: 43 метода с `todo!()` (SdlGlBackend 18 + GlBackend 6 +
EngineHost 19; в `src/lib.rs` grep давал 45 строк с учётом 2 док-упоминаний).
После: **0** (и в коде, и в док-комментариях).

- Трейты [`SdlGlBackend`]/[`GlBackend`]/[`EngineHost`]: дефолты
  нейтральные — no-op/`0`/`None`/`Err("")` (пустая ошибка — чтобы
  вызывающий сам добрался до `SDL_GetError`, как в `r_init_open_gl`);
  статлесс `get_error`/`current_display_mode`/`bits_per_pixel` в
  дефолтах — реальный SDL2 FFI/чистая формула (стиль W3-B079).
  `TodoSdlGlBackend`/`TodoGlBackend`/`TodoEngineHost` сохранены
  (пустые структуры на этих дефолтах, API не менялся).
- [`RealSdlGlBackend`] (алиас `RealSdlGl`) — прямой SDL2 FFI:
  `extern "C"` + `#[link(name = "SDL2")]`, модуль `sdl_gl_ffi`
  (стиль W3-B079): `SDL_SetHint`, `SDL_GL_ResetAttributes`,
  `SDL_GL_Set/GetAttribute` (маппинг [`sdl_gl_attr_value`] сверен с
  `SDL_video.h`: Red=0…ProfileMask=21), `SDL_GL_GetProcAddress`,
  `SDL_GL_LoadLibrary/UnloadLibrary`, `SDL_GL_Create/DeleteContext`,
  `SDL_GL_MakeCurrent`, `SDL_GL_SetSwapInterval`,
  `SDL_GetCurrentDisplayMode` (сырой `RawDisplayMode`: format первым),
  `SDL_Was/Init/Quit video`. Хэндлы — `usize` (0 = нет); слоты `pgl*` —
  локальный `HashMap`-стор адаптера (как у фейка). Аддитивы:
  `init_video`/`shutdown_video`/`video_ready`/`video_driver_name`/
  `current_context`, константы `SDL_GL_*_VALUE`/`SDL_INIT_VIDEO`.
  `nano_gl_get_proc_address`: android — хост-символ nanoGL
  (стиль W3-B075), иначе None (в SDL/libGL символа нет).
- [`RealGlBackend`] (алиас `RealGl`) — прямой GL FFI
  `#[link(name = "GL")]` (стиль W3-B003): `glGetIntegerv/Floatv/String`
  (маппинги [`gl_pname_value`]/[`gl_string_name_value`] сверены с
  `glext.h`/`glcorearb.h`: MaxTextureSize=0x0D33, UnitsARB=0x84E2,
  Aniso=0x84FF, LodBias=0x84FD…), `glEnable(SYNCHRONOUS_ARB=0x8242)`;
  ARB debug-output — dlsym-резолв из `libGL.so.1` при конструировании
  (OnceLock-кэш, `resolve_gl_symbol` экспортирован; null → no-op +
  `has_debug_message_callback/control()`), реальный
  `extern "C"` callback `GL_DebugOutput` (пороги — чистая
  [`gl_debug_output`], строки копятся в thread_local —
  [`RealGlBackend::take_debug_messages`]; `length>=0` читает байты без NUL).
- [`EngineHost`] конкретного адаптера не получил: это шов движка
  (cvar/`Sys_*`/`VID_*`/`host.hWnd`), реального C-хоста у standalone
  нет — остались нейтральные дефолты + `FakeEngineHost`.

Гарды от сегфолтов (проверено ctypes-вызовом той же libSDL2, dummy-драйвер):
`SDL_GL_LoadLibrary` и `SDL_GL_SetSwapInterval` без контекста и
`SDL_GL_MakeCurrent(NULL,NULL)` под dummy **сегфолтят** (нет GL-vtable).
Поэтому: load_library при `!video_ready` или драйвере `dummy` → `Err`
без вызова; `set_swap_interval` без запомненного адаптером контекста →
`Err("")`; `make_current` с window/context == 0 → `Err("")`;
`create_context(0)` → None. На настоящем драйвере все вызовы уходят
в SDL как есть (адаптер запоминает контекст из create/make_current).

Проверка: `CARGO_TARGET_DIR=/tmp/opencode/real-w3b077 cargo test` —
18 passed (13 прежних + 5 новых: нейтральные дефолты всех трейтов,
RealSdl null-гарды/слоты/маппинг, RealGl dlsym-резолв+маппинги,
debug-callback через чистый форматтер, dummy-init smoke только
init+display-mode+hint). Дополнительно: внешний smoke против rlib
(`RealGlBackend` без контекста: vendor=None, integerv/floatv=0 —
семантика Mesa/glvnd, не падение; libGL/libSDL2 в ldd есть).

## Отличия от C (осознанные)

- Флаги cvar (`CVAR_GLCONFIG`/`CVAR_INIT`/`CVAR_READ_ONLY`) заменены
  строковым scope у трейта; `IL_DDS_HARDWARE` — строковым флагом.
- Адреса proc/контекст/окно — `usize`; строки конфига — `String`
  (в C — указатели в GL-библиотеку).
- Callback `GL_DebugOutput` как `extern fn` не воспроизведён: чистая
  функция `gl_debug_output(developer, type, msg) -> Option<String>`.

## NEEDS

- SDL2/GL FFI закрыты realization'ом (см. выше); осталось: путь
  `EGL_LIB` для `SDL_GL_LoadLibrary` (адаптер пробрасывает `path`
  как есть, выбор значения — интегратор), nanoGL-загрузчик
  (`nanoGL_GetProcAddress`/`nanoGL_Init` — хост-символ, на не-android
  сейчас None/no-op), WES-адаптер (`wes_init` — шов EngineHost).
- Интеграция движка: `host.hWnd`, `Sys_CheckParm/GetParmFromCmdLine`,
  `Cvar_Get/Set(+flags)`, `VID_SetMode/DestroyWindow`, `Image_AddCmdFlags`,
  слияние dedup-типов (`GlConfig`/`GlwState`/`GlStateMinimal`/`FrameCounters`,
  индексы `GL_*`, `DllFunc`) с центральными `gl_local.h`/`common.h`.
- `XASH_GL_STATIC`: сейчас только флаг «не резолвить слоты» в plan/procs;
  статическая линковка GL — на стороне адаптера.

## REALIZATION append (дождались concurrent writer, перепроверили)

- Writer дождался: `src/lib.rs` стабилизировался (mtime 19:03:59,
  112895 байт; SUMMARY — 19:04:25), в ходе ожидания размер рос
  (78k→112895), `grep todo!` падал 19 → 1 → 0.
- Before/after `todo!()`: до realization — 43 метода трейтов
  (SdlGlBackend 18 + GlBackend 6 + EngineHost 19); на момент
  dispatch оставался 1; после — **0** (`grep -n 'todo!' src/lib.rs`
  пуст, `unreachable!`/`panic!` тоже нет). Строка про
  невоспроизведённый extern-callback выше перекрыта разделом
  REALIZATION: `RealGlBackend` несёт настоящий
  `unsafe extern "C" fn gl_debug_output_callback`.
- Тела вместо стабов: `RealSdlGlBackend` — SDL2 FFI
  (`extern "C"` + `#[link(name = "SDL2")]`, стиль B079/B076:
  hint/атрибуты/proc/load+unload/create+delete context/make-current/
  swap-interval/display-mode, гарды от dummy-сегфолтов);
  `RealGlBackend` — GL FFI (`#[link(name = "GL")]` +
  dlsym ARB debug-output); дефолты трейтов — нейтральные
  no-op/`0`/`None`/`Err("")`; `Todo*Backend`/`TodoEngineHost`
  сохранены на дефолтах (API не менялся).
- Проверка: `CARGO_TARGET_DIR=/tmp/opencode/real-w3b077c cargo test`
  — **18 passed, 0 failed** (13 исходных + 5 realization).
- Артефактов в батче нет (`target` — внешний, в `/tmp/opencode`).
