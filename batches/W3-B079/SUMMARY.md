# W3-B079 — `xash3d/engine/platform/sdl/vid_sdl.c` → Rust (standalone crate `w3_b079`)

Крейт: `batches/W3-B079/` (`w3_b079`, edition 2021, **zero deps**, только `std`).
Код: `src/lib.rs` (1239 строк с тестами). Тронут только `batches/W3-B079/`.
PASS 1: файлы только, `cargo test` гоняет оркестратор централизованно.

Исходник: 512 строк, целиком под `#if XASH_VIDEO == VIDEO_SDL`.

## Public API

- **Типы (5)**: `qboolean` (=`i32`, dedup), `VidMode` (`(i32,i32)`, dedup),
  `DisplayMode` (`SDL_DisplayMode` минимум: w/h/format/refresh, dedup),
  `RsErr` (`rserr_t`, `repr(C)`, дискриминанты 0–3 как в C),
  `MsgLevel::{Error,Info,Note}` (dedup-минимум `D_*` из файла).
- **Константы (12)**: `QFALSE`/`QTRUE`/`MAX_STRING` (=256, dedup) +
  9 SDL-флагов (`SDL_WINDOW_FULLSCREEN/OPENGL/SHOWN/BORDERLESS/RESIZABLE/
  INPUT_GRABBED/MOUSE_FOCUS/ALLOW_HIGHDPI`, `SDL_WINDOWPOS_CENTERED`;
  значения сверены с SDL2 `SDL_video.h`, dedup).
- **Free fn (4 + impl)**: `sdl_bits_per_pixel` (`((X>>8)&0xFF)`, SDL_pixels.h),
  `is_widescreen`, `truncate_wndname`, `icon_tga_path`, `DisplayMode::new`.
- **Трейт `SdlBackend` (36 методов**, дефолты нейтральные no-window/no-init —
  5 статлесс-методов реальный FFI/`Path::exists`, остальные
  `false`/(0,0)/no-op; реальная реализация — `RealSdlVideo` 36/36): см. ниже.
- **Структура `VidSdl<B: SdlBackend>`**: 45 публичных полей (зеркала
  cvar/host/glw_state/glState/glConfig + конфиг `#ifdef`-веток) и
  **9 публичных методов**: `new`, `startup_gamma` (`VID_StartupGamma`),
  `set_screen_resolution`, `restore_screen_resolution`, `create_window`
  (`VID_CreateWindow`), `destroy_window` (`VID_DestroyWindow`),
  `change_display_settings_fast`, `change_display_settings` (`R_Change...`),
  `set_mode` (`VID_SetMode`). Возвраты C `qboolean` → `bool`.

## Реально портировано (Done)

- `set_mode`: выбор разрешения (-1 auto: `default_mode` или desktop, сброс
  `vid_fullscreen_modified` и установка `DEFAULT_FULLSCREEN`; `vid_mode`
  modified в `[0, num_vidmodes]` → таблица; иначе `scr_width×scr_height`),
  `swap_interval_modified=true`, все три ветки ошибок с откатом к
  prev-режиму (`InvalidFullscreen` → cvar fullscreen=0 + retry windowed →
  при фейле safe-revert; `InvalidMode` → cvar vid_mode=prev_mode → revert;
  успешный revert возвращает `true`, как в C).
- `change_display_settings`: NOMODESWITCH-подмена на desktop+windowed,
  save-mode, `desktopBitsPixel/Width/Height`, widescreen, ветки
  нет-окна→create (`InvalidMode`), fullscreen→set-resolution
  (`InvalidFullscreen`), выход из fullscreen (restore+exit+restoreWindow+
  resizable+bordered+size+drawable+fast), обычный resize.
- `change_display_settings_fast`: cvar width/height всегда; центр окна от
  СТАРЫХ размеров (порядок C сохранён); размеры/widescreen/`SCR_VidInit`
  только при изменении.
- `create_window`: флаги окна (highdpi, resizable если не `disable_resize`,
  fullscreen-набор), фейл→лог+`SDL_GetError`, рекурсия с `gl_msaa=0`/
  `safe+=1`/`GL_SetupAttributes` при `gl_msaa!=0 || safe>=0`, иконка
  (Win32 `.ico` ветка / `.tga` strip+default / Win32-фолбэк при незагрузке),
  `GL_Create/UpdateContext` + гамма при первом создании, drawable→fast.
- `set_screen_resolution` обе ветки: основная (+RECREATE-пересоздание окна с
  `gl_make_current`, результат create в C не проверяется) и FAKEWND
  (fake-окно с перепутанными w/h как в C — `got.h, got.w`, hide/show хоста).
- `restore_screen_resolution` обе ветки (fake: show+destroy fake-окна;
  main fullscreen: minimize+exit fullscreen+`recreate=true`).
- `destroy_window`, `startup_gamma`, `is_widescreen`
  (`w*3!=h*4 && w*4!=h*5`, на `i64` против overflow), `icon_tga_path`,
  `truncate_wndname` (255 симв.), `sdl_bits_per_pixel`.

## Дефолты трейта `SdlBackend` (neutral no-window/no-init, без паник)

31 оконный/engine-метод в дефолтах — нейтральные заглушки в стиле
W3-B076 (`false` где C ждёт NULL/-1, `(0, 0)` для drawable, no-op для
сеттеров/колбэков); настоящие тела — только в `RealSdlVideo` (36/36).
5 статлесс-дефолтов (`closest/current/desktop_display_mode`, `sdl_error`,
`fs_file_exists`) — реальный FFI / `Path::exists`, не заглушки:

- Дисплей/окно (22): `closest_display_mode`, `current_display_mode`,
  `desktop_display_mode`, `create_window`, `destroy_window`,
  `destroy_fake_window`, `set_window_display_mode`, `set_window_fullscreen`,
  `set_window_bordered/grab/resizable/size/position`, `restore_window`,
  `minimize_window`, `show/hide_window`, `show/hide_fake_window`,
  `gl_get_drawable_size`, `gl_make_current`, `sdl_error`.
- GL/engine (11): `build_gamma_table`, `gl_create_context`,
  `gl_update_context`, `gl_delete_context`, `gl_setup_attributes`,
  `scr_vid_init`, `save_video_mode`, `set_cvar_float`, `set_cvar_str`,
  `msg`, `sys_warn`.
- Иконка/FS (3): `fs_file_exists`, `load_and_set_tga_icon`
  (поглощает `FS_LoadImage`+`SDL_CreateRGBSurfaceFrom`+`SDL_SetWindowIcon`+
  `FS_FreeImage`), `win32_set_window_icon` (поглощает статик
  `WIN_SetWindowIcon`: `LoadImage`/`LoadIcon(101)`+`SetClassLong` через
  `SDL_GetWindowWMInfo`; отдельно не портирован).
- `RsErr::Unknown` не возвращается нигде (как в C).

## NEEDS (для integrator)

1. **Dedup**: `qboolean`/`QFALSE`/`QTRUE`/`MAX_STRING`/`VidMode`/
   `DisplayMode`/`MsgLevel`/SDL-флаги с каноническими типами;
   `qboolean` здесь только алиас (внутренние возвраты — `bool`).
2. **Реальный `SdlBackend`** на SDL2+GL (36 методов выше) и
   `FS_LoadImage`-путь иконки с масками `0x000000ff/0x0000ff00/0x00ff0000/
   0xff000000`; Win32-иконка только при `_WIN32 && !XASH_64BIT`.
3. **Зеркала cvar**: поля `fullscreen_cvar`/`vid_mode`/`gl_msaa` обновляются
   вручную после `set_cvar_*` (в C `Cvar_SetFloat` мутирует сам cvar,
   который потом читают `Cvar_VariableInteger`/`->integer`) — держать
   канонический стор и зеркала в синхроне.
4. **Граница `vid_mode <= num_vidmodes`** сохранена как в C, но чтение —
   через `.get()` с фолбэком на `scr_*` вместо C-чтения за концом таблицы;
   уточнить семантику `num_vidmodes` (последний индекс vs count) у владельца.
5. **FAKEWND w/h swap** (`got.h, got.w` в `SDL_CreateWindow`) сохранён —
   подтвердить, что это баг C, прежде чем «чинить».
6. **`gl_initialized`-зеркало**: выставляется после успешного
   `gl_create_context`, сбрасывается в `destroy_window` (в C — внутри
   `GL_Create/DeleteContext`, сверить).
7. **`truncate_wndname` по символам**, в C `Q_strncpy` — по байтам
   (не-ASCII заголовки обрежутся иначе).
8. **Рекурсия `create_window`** при `safe >= 0` от рождения и вечном фейле
   бесконечна (как в C; в движке `safe` стартует с -1) — рассмотреть лимит
   глубины при интеграции.
9. `#ifdef`-ветки смоделированы полями: `use_fakewnd`,
   `window_recreate_platform`, `disable_resize`, `nomodeswitch`,
   `win32_icon_platform`, `default_mode: Option<(i32,i32)>`.

## Тесты

Inline `#[cfg(test)]` (**20**, mock `SdlBackend` с записью вызовов):
widescreen, bits-per-pixel, fast (resize/no-resize, центр от старых
размеров), change-settings (windowed resize / create при отсутствии окна /
fullscreen-fail→`InvalidFullscreen` / выход из fullscreen / NOMODESWITCH),
create-window (retry с MSAA/safe, фейл без ретрая), set-mode (auto,
таблица vidmode, invalid-fullscreen retry, invalid-mode revert),
fakewnd swap, RECREATE, icon-path/truncate, destroy, дискриминанты `RsErr`.

## PLATFORM REALIZATION (SDL2 FFI, без внешних крейтов)

Реальный адаптер: `RealSdlVideo` (алиас `Sdl2Video`) в `src/lib.rs`,
`#[link(name = "SDL2")]` + ручной `extern "C"` по `/usr/include/SDL2`
(SDL 2.32), стиль зеркалит W3-B076 (`sdl2_ffi`-модуль с обёртками,
хэндлы `SDL_Window*`/`SDL_GLContext` как `usize`, 0 = нет). `Cargo.toml`
не тронут (0 зависимостей); линковка с `libSDL2-2.0.so.0` проверена
`ldd` тест-бинаря. Логика `VidSdl` не переписана, трейт не расширен.

Counts (verbatim, grep `todo!()` по `src/lib.rs`):

- До PLATFORM REALIZATION: 38 (36 код в дефолтах трейта + 2 док-упоминания).
- После PLATFORM REALIZATION / до CLEANUP: 33 (31 код + 2 док-упоминания);
  дефолты трейта — 5 real FFI / 31 паникующих.
- После REALIZATION CLEANUP W3-B079: **0** (0 код, 0 док-упоминаний);
  дефолты трейта — 5 real FFI / 31 нейтральных no-window/no-init.
- `RealSdlVideo`: **36/36 real, 0 `todo!()`** (35 настоящих + 1
  платформенный no-op `win32_set_window_icon` — ветка `_WIN32`-only,
  на Linux вызова нет по построению `VidSdl`); секция `RealSdlVideo`/
  `sdl2_ffi` в CLEANUP не тронута (хеш секции до/после совпал).

CLEANUP-правка дефолтов (только трейт `SdlBackend`, стиль W3-B076
«без окна»): `false` — `create_window`, `set_window_display_mode`,
`set_window_fullscreen`, `gl_create_context`, `gl_update_context`,
`load_and_set_tga_icon` (6, как NULL/-1 и null-guard в `RealSdlVideo`);
`(0, 0)` — `gl_get_drawable_size` (1); no-op — остальные 24
(окна/контекст/cvar/лог/гамма/`SCR_VidInit`/`R_SaveVideoMode`/иконка).
Статлесс-дефолты (`closest/current/desktop_display_mode`, `sdl_error`,
`fs_file_exists`) без изменений — реальный FFI / `Path::exists`.

По группам (как в секции дефолтов трейта выше):

- Дисплей/окно (22 real / 0): `SDL_GetClosest/Current/DesktopDisplayMode`
  (сырой `SDL_DisplayMode{format,w,h,refresh,driverdata}` по хидеру),
  `SDL_CreateWindow` (флаги вызывающего, в т.ч. `SDL_WINDOW_OPENGL` из
  `VidSdl::base_flags`) / `SDL_DestroyWindow`, `SDL_SetWindowDisplayMode`,
  `SDL_SetWindowFullscreen(FULLSCREEN|0)`, `SDL_SetWindowBordered/Grab/
  Resizable/Size/Position`, `SDL_Restore/Minimize/Show/HideWindow`,
  `SDL_GL_GetDrawableSize`, `SDL_GL_MakeCurrent`, `SDL_GetError`.
  Main/fake — два слота: `title == "fakewnd"` → fake-слот, иначе main
  (в C это `host.hWnd` vs статик `fakewnd`); создание в занятый слот
  сначала уничтожает старое окно слота.
- GL/engine (11 real / 0): `gl_create_context` = `SDL_GL_CreateContext` +
  make-current + swap-interval; `gl_update_context` = make-current +
  swap (без контекста — как create); `gl_delete_context` =
  `SDL_GL_DeleteContext`; `gl_setup_attributes` = `SDL_GL_SetAttribute`
  (RGBA8, depth 24, stencil 8, doublebuffer, MSAA из поля адаптера;
  no-op до видео-иницита); `build_gamma_table` — настоящая формула
  `255*(i/255)^gamma` в два стора по 256 байт; `scr_vid_init`/
  `save_video_mode`/`set_cvar_float|str`/`msg`/`sys_warn` — локальный
  стор адаптера (счётчик, saved-mode, HashMap cvar с синком `gl_msaa`,
  лог/варнинги) — зеркало для интегратора в канонические вызовы движка.
- Иконка/FS (3 real / 1 платформенный no-op): `fs_file_exists` =
  `Path::exists`; `load_and_set_tga_icon` = свой TGA-декодер
  (type 2/10 truecolor, 3/11 gray; 24/32/8 бит; origin по дескриптору;
  colormapped и 15/16 бит → `false`) + `SDL_CreateRGBSurfaceFrom`
  (маски `0x000000ff/0x0000ff00/0x00ff0000/0xff000000`, как FS-путь в C)
  + `SDL_SetWindowIcon` + `SDL_FreeSurface`; `win32_set_window_icon` —
  no-op на не-Windows (на Windows — пустой cfg-блок: без winapi-крейтов
  ресурс 101 не воспроизводится, подставляет интегратор).

Нюансы:

- Null-хэндлы не дёргают SDL: сеттеры окна → `false`/no-op, drawable →
  (0,0), GL без окна → `false`. Дисплей-запросы под guard
  `SDL_WasInit(SDL_INIT_VIDEO)`: без иницита `None`/нулевой `DisplayMode`.
- `create_window` сама поднимает `SDL_InitSubSystem(SDL_INIT_VIDEO)`
  если не поднята; фейл иницита (headless) → graceful `false`, как NULL
  в C. `destroy_window` главного окна ЗАБЫВАЕТ GL-контекст без
  `SDL_GL_DeleteContext` (SDL и так уничтожает его с окном —
  double-free был бы хуже; обычный путь `VidSdl::destroy_window`
  зовёт `gl_delete_context()` заранее).
- Swap interval в трейте нет: аддитивно — поле + `set_swap_interval()`
  (`SDL_GL_SetSwapInterval`, без контекста `false`, значение запомнено
  и применяется в create/update). Прочие аддитивы (трейт не расширен):
  `init_video`/`shutdown_video`/`video_ready`/`video_driver_name`,
  `with_window`, ptr-доступоры, `gamma_table_for`, `decode_tga_to_rgba`,
  константы `SDL_INIT_VIDEO`/`SDL_GL_*`. `Drop` намеренно нет —
  `SDL_QuitSubSystem` закрыл бы подсистему, поднятую приложением снаружи.

Тесты: после CLEANUP — 26 passed, 0 failed
(`CARGO_TARGET_DIR=/tmp/opencode/real-w3b079c cargo test`); до CLEANUP
старые 20 зелёные + 6 новых = 26 passed: null-guard
без окна, гамма-формула (тождество/монотонность), TGA raw+RLE декод
и битый вход, cvar-стор/логи/счётчики + синк `gl_msaa`, fast-путь
`VidSdl<RealSdlVideo>` на сторе, dummy smoke — только
`SDL_InitSubSystem(SDL_INIT_VIDEO)` при `SDL_VIDEODRIVER=dummy`
(на этой машине init возвращает 0, драйвер `dummy` — проверено
ctypes-вызовом той же libSDL2; окно в тестах НЕ создаётся, при
недоступном драйвере тест идёт по graceful `Err`-ветке).

## RUNTIME WINDOW (window+GL bring-up примитив)

Только `src/lib.rs` батча (+1 константа, +1 FFI-функция/обёртка);
`SdlBackend`/`VidSdl` не тронуты, `Cargo.toml` не тронут (0 deps,
линк `SDL2` как раньше). Это платформенный примитив для хоста —
движковый vid-слой подключит его позже, сейчас не зовёт.

API:

- `pub struct WindowGlContext` — владелец `RealSdlVideo` (внутри
  `SDL_Window*`/`SDL_GLContext` как `usize`, 0 = нет). `title ==
  "fakewnd"` не работает (fake-слот адаптера, см. секцию выше).
- `pub fn create_window_gl(title:&str, w:i32, h:i32,
  fullscreen:bool) -> Result<Self, String>` — шаги настоящими
  методами адаптера: `swap_interval=0` (поле, применится внутри
  `gl_create_context`) -> `init_video()` только если
  `!video_ready()` (`SDL_InitSubSystem(SDL_INIT_VIDEO)`) ->
  `gl_setup_attributes()` -> трейт-`create_window` с
  `SDL_WINDOW_OPENGL|SDL_WINDOW_SHOWN` (+`SDL_WINDOW_FULLSCREEN_DESKTOP`
  при `fullscreen`, centered) -> трейт-`gl_create_context` (внутри:
  `SDL_GL_CreateContext` + make-current + swap-interval) -> явный
  трейт-`gl_make_current()` -> аддитивный `set_swap_interval(0)`
  (реальный `SDL_GL_SetSwapInterval`). Фейл любого шага ->
  `Err("<шаг>: <SDL_GetError>")`; частично поднятое чистится в
  самом методе (контекст перед окном, как `VidSdl::destroy_window`),
  `shutdown_video()`/`SDL_QuitSubSystem` — только если подсистему
  поднял этот вызов (`initted_here`), refcount хоста не тронут.
- `pub fn swap_buffers(&self)` — новый FFI `SDL_GL_SwapWindow`
  (`sdl2_ffi::gl_swap_window`, null-guard по хэндлу 0).
- `pub fn size(&self) -> (i32, i32)` — `SDL_GL_GetDrawableSize`
  через тот же `sdl2_ffi`-вызов, что у `RealSdlVideo` (трейт-метод
  `&mut`, здесь `&self`); drawable-размер, HiDPI-aware.
- `pub fn window_ptr(&self) -> usize` / `gl_context_ptr(&self) ->
  usize` — сырые хэндлы (после `Ok` ненулевые).
- `Drop`: трейт-`gl_delete_context()` затем трейт-`destroy_window()`,
  null-safe (ffi-обёртки пропускают 0); `SDL_QuitSubSystem` в `Drop`
  НЕ зовётся, как у `RealSdlVideo` (подсистему мог поднять хост).
- Константа `SDL_WINDOW_FULLSCREEN_DESKTOP =
  SDL_WINDOW_FULLSCREEN|0x1000` (сверена с `SDL_video.h`).

Guard headless vs headed:

- Headless: `create_window_gl` -> `Err(String)` с `SDL_GetError`,
  паники нет, `Self` не строится, окна нет. Проверено реальными
  прогонами ignored-теста (падает только его `expect`, либа
  возвращает `Err`): `SDL_VIDEODRIVER=no_such_driver_xyz` ->
  `"SDL_InitSubSystem(SDL_INIT_VIDEO): no_such_driver_xyz not
  available"`; `SDL_VIDEODRIVER=dummy` ->
  `"SDL_CreateWindow: OpenGL support is either not configured in
  SDL or not available in current SDL video driver (dummy) or
  platform"`. Null-контекст (`&self`-методы + `Drop` на хэндлах 0)
  — no-op, SDL не дёргается.
- Headed: окно 64x64 + контекст + один `swap_buffers()` — только
  ручной ignored-тест ниже; default `cargo test` окно НЕ открывает.
  `--ignored` без env `RUST_ENGINE_SDL_SMOKE=1` — тихий no-op
  (проверено: `1 passed`).

Тесты (counts verbatim):

- Default (`CARGO_TARGET_DIR=/tmp/opencode/rt-w3b079 cargo test`):
  `27 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out`
  (старые 26 зелёные + новый `window_gl_context_null_handles_are_graceful`).
- Ignored компилируется: `cargo test --no-run` собран,
  `cargo test -- --list` -> `28 tests, 0 benchmarks` (в списке есть
  `window_gl_context_headed_smoke`).
- Ручной headed-прогон:
  `RUST_ENGINE_SDL_SMOKE=1 cargo test window_gl_context_headed_smoke -- --ignored`
  (создаёт окно 64x64, контекст, один swap, drop чистит). В этой
  сессии НЕ запускался (видимое окно на десктопе юзера без спроса
  не открываем) — только компиляция + Err-ветки выше.
