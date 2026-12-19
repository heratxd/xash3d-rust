# W3-B026 — input_evdevkey.c

Источник: `xash3d/engine/client/input_evdevkey.c` (444 строки)
Крейт: `w3_b026`, edition 2021, ZERO deps, `src/lib.rs`

## API (done)

- `EVDEV_KEYCODES: [SdlScancode; 249]` — таблица из C 1-в-1 (индекс = evdev `KEY_*`,
  значение = `SDL_SCANCODE_*`, комментарии с именами сохранены); 156 distinct SDL-scancode,
  константы сгенерированы из системного `/usr/include/SDL2/SDL_scancode.h`.
- `keycode_from_evdev_sdl(keycode, value)` — ветка `#ifdef XASH_SDL`: таблица ->
  `sdl_get_key_from_scancode` -> switch (BACKSPACE/стрелки/ALT/SHIFT/CTRL/INS/DEL/PGUP/PGDN/
  HOME/END/VOLUMEDOWN->`'e'`/VOLUMEUP->`K_SPACE`) -> F1..F12 `scancode+77` ->
  KP_1..KP_0 `scancode-41` (BUGBUG оригинала сохранён: напр. KEY_KP7 даёт 54).
- `keycode_from_evdev_direct(keycode, value)` — ветка `#else`: прямой switch на 69 кейсов
  (цифры/буквы -> ascii, KP* -> `K_KP_*`, модификаторы, стрелки), default 0.
- `keycode_from_evdev(keycode, value)` — `KeycodeFromEvdev` оригинала; алиас SDL-ветки
  (основная сборка Xash).
- `sdl_get_key_from_scancode` (dedup) — реплика `SDL_default_keymap` SDL2
  (`SDL_keyboard.c`, release-2.30.x): печатные -> ascii, именованные ->
  `SDL_SCANCODE_TO_KEYCODE` (`sc | 1<<30`), дыры карты (вкл. LANG1..5,
  INTERNATIONAL3 — у них нет дефолтного keycode) -> 0, вне [0,291) -> 0.
- Dedup-константы: `K_*` (keydefs.h, все использованные + F1..F12/KP_* полный набор),
  `KEY_*` (linux input-event-codes.h, только direct-switch), `SDL_SCANCODE_*`/`SDLK_*`
  (SDL2), `EV_KEY`/`EV_SYN`, типы `SdlScancode`/`SdlKeycode = i32`.
- Evdev IO (dedup, локально): `EvdevEvent` (минимум `input_event`: sec/usec/type_/code/value),
  трейт `EvdevKeyReader::read_event`, хелперы `keycode_from_event` и `next_keycode`
  (фильтр EV_KEY, как вызов в `input.c:383`). В самом `input_evdevkey.c` чтения
  устройства нет — оно в `input.c` (`read(fd,&ev,sizeof ev)` на строку 3xx, фильтр EV_KEY;
  BTN_* мыши там же, мимо этого файла).

## Отклонение от C (сознательно)

- Граница таблицы: в C `keycode < sizeof(EVDEV_Keycodes)` — байты (996), т.е.
  [249,996) — UB-чтение за таблицей. В Rust: `0 <= keycode < 249`, иначе UNKNOWN->0.
  Для остальных входов поведение идентично (включая `F1..F12`/`KP` арифметику и возврат
  сырого keysym для ключей вне switch, напр. KP_ENTER -> `TO_KEYCODE(88)`).

## STUB

- `EvdevDevice::open(path)` — `todo!()`: реальный `open("/dev/input/event*")` + `read` +
  `ioctl(EVIOCGRAB)` живут в `input.c` (`Evdev_FillEventQueue`), не в портируемом файле.
- `impl EvdevKeyReader for EvdevDevice::read_event` — `todo!()` по той же причине.

## NEEDS (PASS 2 / дедуп)

- Заменить dedup-копии на канонические: `K_*` (keydefs), `KEY_*` и `EvdevEvent`/`EV_*`
  (platform input layer), `SDL_*` (SDL2-биндинг или общий scancode-модуль).
- Реальный `EvdevDevice`: open/read/`EVIOCGRAB` + сборка `EvdevEvent` из байтов
  `struct input_event` (input.c), BTN_LEFT/MIDDLE/RIGHT -> K_MOUSE* — там же, не здесь.
- Недефолтная SDL-раскладка (`SDL_SetKeymap`) для `sdl_get_key_from_scancode` — если
  движок начнёт её менять; сейчас только default keymap, как предполагает вызов из C.
- Тесты: spots таблицы, реплика SDL keymap, обе ветки (вкл. BUGBUG KP и VOLUMEDOWN->'e'),
  mock `EvdevKeyReader` с фильтром EV_KEY.

## RUNTIME VIEW API

Расхождение с постановкой runtime-прохода: этот батч — порт
`input_evdevkey.c`, а не `cl_view.c`; до этого прохода в нём не было
`SetupRefDef`/`ViewHost`/refdef-типов и было 5 тестов (не 20).
Поэтому view API добавлен аддитивно с нуля по семантике
`engine/client/cl_view.c` `V_SetupRefDef`; существующий evdev API не тронут.

Точные новые сигнатуры (`src/lib.rs`, раздел RUNTIME VIEW API):

```rust
pub type Vec3 = [f32; 3];
pub fn bound_f32(low: f32, num: f32, high: f32) -> f32
pub fn calc_fov_y(fov_x: &mut f32, width: f32, height: f32) -> f32
pub struct FrameViewInput { pub realtime: f64, pub frametime: f64, pub fov: f32, pub scr_width: i32, pub scr_height: i32 }
impl Default for FrameViewInput // realtime 0.0, frametime 0.0, fov 90.0, scr_width 640, scr_height 480
pub struct FrameViewState { pub origin: Vec3, pub angles: Vec3, pub view_ofs: Vec3, pub velocity: Vec3, pub punchangle: Vec3, pub viewsize: i32 }
impl Default for FrameViewState // нули + viewsize 120 (полный экран)
pub struct FrameRefDef { pub origin: Vec3, pub angles: Vec3, pub vieworg: Vec3, pub fov: f32, pub fov_y: f32, pub viewport: [i32; 4], pub punchangle: Vec3, pub realtime: f64, pub frametime: f64 }
pub fn compute_frame_view(input: &FrameViewInput, state: &FrameViewState) -> FrameRefDef
pub trait ViewHost { fn view_origin(&self) -> Vec3; fn view_angles(&self) -> Vec3; fn view_ofs(&self) -> Vec3; fn view_velocity(&self) -> Vec3; fn punchangle(&self) -> Vec3; fn viewsize(&self) -> i32; fn frame_view_state(&self) -> FrameViewState }
pub fn compute_frame_view_from_host<H: ViewHost>(input: &FrameViewInput, host: &H) -> FrameRefDef
```

Все методы `ViewHost` — с нейтральными дефолтами (нули, `viewsize=120`);
`frame_view_state` собирается из getter'ов. `RealClientHost` (W2-B019)
имплементирует только нужные getter'ы и зовёт `compute_frame_view_from_host`
каждый кадр; `compute_frame_view` — прямой вариант со state.

Mapping на C (`engine/client/cl_view.c`, `V_SetupRefDef`):

- `FrameViewInput.realtime` -> `cl.time` -> `refdef.time` (cl_view.c:56;
  в Rust хранится `f64`, в C — `float`); `frametime` -> `host.frametime`
  (`refdef.frametime`, cl_view.c:57); `fov` -> cvar `scr_fov`
  (`cl.scr_fov`, cl_view.c:89,92); `scr_width`/`scr_height` -> cvars
  `scr_width`/`scr_height` (cl_view.c:78-79).
- `FrameViewState.origin` -> `cl.frame.client.origin` /
  `cl.predicted.origin` (-> `refdef.simorg`, cl_view.c:102,111);
  `view_ofs` -> `viewheight` (cl_view.c:104,112); `punchangle` ->
  `refdef.punchangle` (cl_view.c:105,114); `viewsize` ->
  `scr_viewsize->integer` (cl_view.c:61,76).
- viewport: `sb_lines` 48/24/0 при viewsize <110 / >=110 / >=120 и
  `size = min(viewsize, 100)` (cl_view.c:70-87) — 1-в-1, кроме clamp'а
  отрицательных/вырожденных значений в 0 (защита runtime-входов).
- FOV: `bound(10.0, scr_fov, 150.0)` (cl_view.c:89) -> `fov_x`;
  `calc_fov_y` = `V_CalcFov` (`engine/client/gl_rmath.c`, вызов
  cl_view.c:93). Widescreen `V_AdjustFov` (cl_view.c:96-97) НЕ
  применяется: в нейтральном API нет `glState.wideScreen`/`r_adjust_fov`.
- `FrameRefDef.vieworg = origin + view_ofs`,
  `angles = state.angles + punchangle`: в C это ставит клиентская DLL
  (`pfnCalcRefdef`), не `V_SetupRefDef`; здесь runtime-производные,
  задокументированы как таковые. `V_SetupOverviewState`/overview здесь нет.
- Не конечные входные компоненты -> 0 (fov -> 90 до clamp); вырожденный
  viewport в `calc_fov_y` возвращает clampнутый `fov_x` вместо деления на 0.

Тесты: до прохода 5 passed; добавлены 2 (`compute_frame_view_default_input`:
`fov == input.fov`, `viewport == [0, 0, 640, 480]`, origin конечен;
`compute_frame_view_applies_state_clamps_fov_and_host`: clamp fov 200->150,
viewport при viewsize=100, vieworg/angles с punchangle, путь через `ViewHost`).
Итого после: `7 passed; 0 failed` (unit) + `0 passed` doc-tests.
Проверка: `CARGO_TARGET_DIR=/tmp/opencode/rt-w3b026 cargo test` — GREEN.
