# W3-B076 — platform/sdl/events.{c,h} (685 + 27 строк)

SDL event handlers движка: перевод SDL-событий в engine key/mouse/touch/joy,
text-input режим, window events, init джойстиков (старый и GameController API).

## API готово (реально, `src/lib.rs`)

- `translate_scancode(scancode, num_lock) -> KeyTranslation` — чистый перевод
  1-в-1: диапазоны `A-Z`→`'a'`, `1-9`→`'1'`, `F1-F12`→`K_F1` (else-if цепочка
  оригинала), весь switch (стрелки, модификаторы, KP с NumLock-развилкой,
  punctuation), `Ignored` (mute/volume/brightness), `UnknownScancode`,
  `UnknownKey`, `PrintScreen`.
- `SdlashEvents` (несёт C-статики: `wheelbutton`, тач-`scale`, `joy`/
  `gamecontroller` id) с методами:
  - `key_event` — порт `SDLash_KeyEvent`: Ctrl+буква в text-input →
    `char_event(scancode-A+1)` и return; PrintScreen → `force_draw_version`
    **и** `Key_Event(scancode)` (quirk оригинала сохранён: `keynum` в C там
    не переприсваивается); неизвестные — только лог при down.
  - `mouse_event` — порт `SDLash_MouseEvent` + чистая `mouse_button_engine_key`
    (`K_MOUSE1-1+button`; кнопка 2 даёт 242=`K_MOUSE3` по keydefs — как в C).
  - `input_event` — посимвольно по байтам, utf8/non-utf8 ветки, пропуск нулей.
  - `enable_text_input(enable, force)` — порт `SDLash_EnableTextInput`
    (force-ветка не трогает `host.textmode`, soft-enable ставит его всегда).
  - `event_filter` — порт `SDLash_EventFilter`: flush wheelbutton в начале
    каждого события, mouse motion/button/wheel, key, touch (детект
    «пиксельных» координат `scale=2` + нормализация по `scr_width/height`),
    text input, joystick (axis/ball/hat/button/device), GameController
    (своп триггеров LEFT↔RIGHT, пропуск `INVALID`, таблица кнопок через
    `controller_button_to_engine` — индекс 0 = `K_AUX16`), `Quit`→`sys_quit`,
    window events (moved/restored/focus/minimized/close/resized/maximized;
    игнор чужого окна и shutdown/restart/dedicated).
  - `run_events` — poll-цикл до `host.crashed || host.shutdown_issued`.
  - `joy_init(numjoy)` + приватные `joy_init_old`/`joy_init_new` — порт
    `SDLash_JoyInit*`: `-sdl_joy_old_api` → старый API, иначе GameController;
    подсчёт устройств, закрытие предыдущего хэндла, выбор по индексу,
    event-state переключения, `MsgDev`-логи текстами оригинала, возврат
    числа найденных устройств (0 при ошибках).
- Константы: `K_*` из `keydefs.h`, SDL scancode'ы/`KMOD_*`/`SDL_TOUCH_MOUSEID`/
  `SDL_INIT_*`, controller axis, `SDL_WINDOWEVENT_*`, `FORCE_DRAW_VERSION_TIME`,
  `VID_NOMODE` — все помечены `dedup` (интегратор сведёт с общими типами).
- Типы: `qboolean` (=`c_int`, dedup), `HostState` (dedup common.h),
  `TouchEventType` (dedup touch.h), минимальные модели SDL-событий
  (`KeyboardEvent`, `MouseButtonEvent`, `MouseWheelEvent`, `FingerEvent`,
  `Joy*Event`, `Controller*Event`, `WindowEvent`) и объединённый `SdlEvent`.
- Трейт `EngineSink` (required-методы): все вызовы движка и чтение
  `host`/конваров. В тестах — записывающий мок; 20 unit-тестов покрывают
  перевод клавиш, Ctrl-путь, PrintScreen-quirk, NumLock, мышь, колесо,
  тач-scale, контроллер-таблицу/своп, window events, text-input, joy_init.
  Проверка: `cargo test` — 20 passed (PASS 1; центральный прогон — за оркестратором).

## API — стабы (`todo!()` в дефолтных impl трейта `SdlEvents`, нужен SDL2)

- Очередь/модификаторы: `poll_event`, `get_mod_state`, `is_text_input_active`,
  `start_text_input`, `stop_text_input`, `get_scancode_name`.
- Окно: `get_window_id`, `gl_get_drawable_size`.
- Подсистемы/ошибки: `was_init`, `init_subsystem`, `get_error`.
- Joystick: `num_joysticks`, `joystick_name_for_index`, `joystick_open/close`,
  `joystick_name`, `joystick_num_axes/hats/buttons/balls`.
- GameController: `is_game_controller`, `game_controller_name_for_index`,
  `game_controller_open/close`, `game_controller_name`, `get_vendor/product/
  product_version`, `game_controller_add_mappings_from_file`,
  `game_controller_event_state`, `joystick_event_state`.
  Всего 33 метода с `todo!()` (все — тонкий SDL2 FFI адаптер, пишет интегратор).

## Отличия от C (осознанные)

- Кнопка GameController вне таблицы (индекс ≥16): в C — чтение за массивом
  (UB); здесь пропуск события.
- `ControllerAxis`: в C сравнение `(Uint8)INVALID` — в порту поле `axis: u8`,
  проверка с `0xFF` (`SDL_CONTROLLER_AXIS_INVALID_U8`).
- Два вызова `SDL_GetModState()` в `SDLash_KeyEvent` (numLock + Ctrl-чек)
  свёрнуты в один; значение между ними не меняется.
- Блок vendor/product в логе `joy_init_new`: в C под `#if SDL >= 2.0.6`,
  здесь вызовы трейта безусловны (адаптер решит доступность).
- `R_ChangeDisplaySettingsFast` при `MAXIMIZED` берёт размер через
  `gl_get_drawable_size` трейта; при `RESIZED` — `data1/data2` события. Как в C.
- Не портированы: `#ifdef TOUCHEMU` ветки (мышь-эмуляция тача) и
  `#if TARGET_OS_IPHONE` (`IOS_StartBackgroundTask`) — в обычном SDL-билде
  не компилируются; поля `x/y` в mouse-событиях оставлены для будущего.

## NEEDS

- SDL2-адаптер для `SdlEvents` (ZERO-deps крейт SDL не тянет): FFI к
  `SDL_PollEvent`, `SDL_GetModState`, text-input, joystick/gamecontroller
  open/close/имена/счётчики, `SDL_GetWindowID`, `SDL_GL_GetDrawableSize`,
  `SDL_GameControllerAddMappingsFromFile("controllermappings.txt")`;
  маппинг `SDL_Event` union → `SdlEvent`, хэндлы → `usize` id.
- Интеграция `EngineSink`: `Key_Event`, `CL_CharEvent`, `IN_*`, `Joy_*`,
  `S_Activate`, `Cvar_SetFloat`, `VID_*`, `R_ChangeDisplaySettingsFast`,
  `Sys_Quit`, `Sys_CheckParm`, `MsgDev(D_INFO)` и доступ к полям
  `host`/`vid_fullscreen`/`snd_mute_losefocus`/`scr_width`/`scr_height`/`cl_charset`.
- Dedup при интеграции: `K_*` → keydefs.rs, `qboolean` → types.rs,
  `HostState`/`TouchEventType`, SDL-константы и модели событий → SDL bindings.
- TOUCHEMU-режим мыши и iOS background task — отдельными портами при нужде.
- Проверка на живом SDL-окне (клавиатура/мышь/колесо/геймпад) — после адаптера.

## PLATFORM REALIZATION (SDL2 FFI, без внешних крейтов)

Реальный адаптер: `Sdl2Events` (алиас `RealSdlEvents`) в `src/lib.rs`,
`#[link(name = "SDL2")]` + ручной `extern "C"` по `/usr/include/SDL2`
(SDL 2.32); `Cargo.toml` не тронут (0 зависимостей), линкуется с
`libSDL2-2.0.so.0` (проверено `ldd`). Декодинг сырого `SDL_Event` (буфер
`[u8; 56]`, `sizeof` и все `offsetof` сверены C-программой по хидерам)
идёт в существующие `SdlEvent`-модели → существующие
`event_filter`/`translate_scancode`/`key_event` (логика не переписана);
публичный хелпер `decode_raw_sdl_event(&[u8;56]) -> Option<SdlEvent>`.

Counts verbatim (факт по файлу; в задании/старой секции было «33» —
в трейте фактически 31 метод, `todo!()` в трейте было 31):

- `Sdl2Events`: 31 real, 0 stub, 0 `todo!()` (осталось 0 во всём файле).
- Дефолты трейта `SdlEvents`: 29 real FFI, 2 no-window fallback
  (`get_window_id` → 0, `gl_get_drawable_size` → (0,0) — окну взяться
  неоткуда, в C это `host.hWnd`; `Sdl2Events` хранит `SDL_Window*` как
  `usize` (`with_window`/`set_window`) и оба метода переопределяет реально).

По группам (real в `Sdl2Events` / stub):

- Очередь/моды/текст (6 real / 0): `poll_event` (`SDL_PollEvent`, цикл с
  пропуском немаппящихся типов), `get_mod_state`, `is_text_input_active`,
  `start_text_input`, `stop_text_input`, `get_scancode_name`.
- Окно (2 real / 0): `get_window_id` (`SDL_GetWindowID(window)`),
  `gl_get_drawable_size` (`SDL_GL_GetDrawableSize(window,...)`).
- Подсистемы/ошибки (3 real / 0): `was_init`, `init_subsystem`
  (`SDL_InitSubSystem`), `get_error`.
- Joystick (9 real / 0): `num_joysticks`, `joystick_name_for_index`,
  `joystick_open/close`, `joystick_name`, `joystick_num_axes/hats/
  buttons/balls`.
- GameController (11 real / 0): `is_game_controller`,
  `game_controller_name_for_index`, `game_controller_open/close`,
  `game_controller_name`, `get_vendor/product/product_version`,
  `game_controller_add_mappings_from_file`, `game_controller_event_state`,
  `joystick_event_state`. Итого: 31 real / 0 stub.

Нюансы реализации:

- `SDL_GameControllerAddMappingsFromFile` в SDL 2.32 — макрос, символа в
  либе нет: сделан прямой эквивалент `SDL_RWFromFile(path,"rb")` +
  `SDL_GameControllerAddMappingsFromRW(rw,1)`; NULL-rw / NUL в пути → -1.
- Null-хэндлы (`usize` 0) не дёргают SDL: имена → `""`, счётчики/vendor/
  product/version/axis/button → 0, close → no-op.
- `poll_event`: немаппящиеся типы (`SDL_CONTROLLERDEVICEREMAPPED` и пр.)
  вычитываются из очереди и пропускаются, `None` — только при пустой
  очереди (иначе `run_events` встал бы посреди потока, в C игнор в фильтре).
- Клавиатура: `down = (type == SDL_KEYDOWN)`, `scancode @16`; repeat не
  фильтруется (в порт-модели поля нет, как в C-чтении только scancode).
- Аддитивные хелперы поверх трейта (трейт не расширен): `Sdl2Events::init`
  (`SDL_Init`), `game_controller_get_axis` (`SDL_GameControllerGetAxis`),
  `game_controller_get_button` (`SDL_GameControllerGetButton`),
  `game_controller_get_attached`, `decode_raw_sdl_event` — 5 шт.

Тесты: старые 20 зелёные + 3 новых = 23 passed
(`CARGO_TARGET_DIR=/tmp/opencode/plat-w3b076 cargo test`): синтетический
декодер сырого события (key→`translate_scancode`, text, mouse, wheel,
window, joy axis, controller device, quit, немаппящиеся → None),
null-хэндлы, headless smoke (`SDL_VIDEODRIVER=dummy`, `SDL_Init(SDL_INIT_EVENTS)`
через `init`, `was_init` флоу, пустой poll → `None`; при недоступном
драйвере тест не флапает — только спрашивает ошибку и выходит).
