# W3-B027 — joyinput.c + joyinput.h

Источник: `xash3d/engine/client/joyinput.c` (473 строки) + `joyinput.h` (43 строки)
Крейт: `w3_b027`, edition 2021, ZERO crates-deps (линк системного `SDL2` через FFI), `src/lib.rs`

## API готово (реальная логика)

- Типы/константы: `Byte=u8`, `Qboolean=bool` (dedup), `SHRT_MAX=0x7FFF`,
  `MAX_AXES=6`, `JOY_SIMULATED_HAT_ID=-1`, hat-маска `JOY_HAT_*` (9 констант из .h),
  коды клавиш `K_UPARROW/DOWNARROW/LEFTARROW/RIGHTARROW=128..131`, `K_JOY1=203`,
  `K_JOY2=204`, `K_AUX1=207` (dedup: engine/keydefs.h).
- `EngineAxis` (Side/Fwd/Pitch/Yaw/Rt/Lt/Null = 0..6) + алиасы `JOY_AXIS_*`,
  `index()/from_index()/from_raw()/is_trigger()/is_stick()`, `DEFAULT_AXES_MAP`
  (дефолтный `joyaxesmap[]`).
- `JoyAxis{val,prevval}` и `JoyConfig` — все 16 convar из `Joy_Init` с
  дефолтами 1:1: pitch/yaw=100.0, side/forward=1.0, lt/rt_threshold=-16384,
  side/forward_key_threshold=24576, все deadzone=0, axis_binding="sfpyrl",
  found=0.0 (float + `found_integer()` = trunc), index=0, enable=1.
  Плюс поле `sdl_look_inverted` (compile-time `#if XASH_SDL` в C; дефолт true).
- `JoyState` (глобалы .c одним стейтом) и методы-зеркала:
  `is_active` (Joy_IsActive), `hat_motion_event`, `process_trigger`,
  `get_hat_value_for_axis`, `process_stick`, `axis_motion_event`,
  `ball_motion_event` (UNDONE no-op, как в C), `button_event`,
  `add_event`, `remove_event`, `finalize_move`, `init_with_backend`,
  `init_from_found_count`, `shutdown`, `refresh_axis_binding_if_modified`,
  `poll_and_dispatch`. Лог MsgDev -> `logs: Vec<JoyLogMessage>` (+`take_logs`).
- Чистая математика отдельными функциями: `apply_deadzone` (строгие границы),
  `axis_crossed_above/below`, `hat_value_for`, `parse_axis_binding`
  (s/f/y/p/r/l -> оси, прочее -> Null), `convert_joy_button`
  (`>32 -> (b&31)+K_AUX1` с флагом конверсии), `MoveDelta`.
- Traits (dedup-платформа): `JoystickBackend{init, poll_events}` +
  дефолтные `poll_axes/poll_buttons`; `KeySink{key_event, key_is_down,
  key_num_to_string}` (dedup Key_Event/Key_IsDown/Key_KeynumToString из keys.c).
  `JoyState.in_menu/in_console` — снимок dedup `CL_IsInMenu/CL_IsInConsole`.
- Trigger/stick/hat-пороги, эдж-детект (press `val>thr && prev<=thr`,
  release `val<thr && prev>=thr`), button-конверсия, FinalizeMove-scaling
  (`sens * axis/SHRT_MAX`, pitch/yaw × frametime, обе SDL-ветки знаков) — всё
  настоящее, покрыто юнит-тестами (24 теста в `#[cfg(test)]`: 15 исходных
  сохранены целиком + 9 realization, см. ниже).

## REALIZATION (Linux SDL2 FFI; было 6 заглушечных тел, стало 0)

Трейт оказался SDL-shaped (`init`/`poll_events` = `SDLash_JoyInit` +
SDL event loop из `platform/sdl/events.c`), поэтому взята ветка SDL2 FFI
(стиль W3-B076), а не только очередь:

- `SdlJoystickBackend` (stateful: `joy`/`controller` хэндлы как `usize`,
  0 = нет; `old_api`; `logs` = MsgDev D_INFO инита; `last_error`;
  `Drop` = close) + `mod sdl2_ffi` (`extern "C"`, `#[link(name="SDL2")]`,
  подмножество SDL 2.32 без крейтов).
  - `init` New = `SDLash_JoyInit_New` 1:1: `WasInit/InitSubSystem(GAMECONTROLLER)`,
    `AddMappingsFromFile("controllermappings.txt")` (через RW-эквивалент макроса,
    символа экспортируемого нет — как в B076), счёт `IsGameController`,
    листинг имён (C-цикл по `num`, не `temp`, сохранён), `GameControllerOpen(numjoy)`,
    лог `name (vendor:product:version)`, `GameControllerEventState(ENABLE)` +
    `JoystickEventState(DISABLE)`, возврат числа контроллеров.
  - `init` Old = `SDLash_JoyInit_Old`: `JOYSTICK`-подсистема, `JoystickOpen`,
    лог axes/hats/buttons/balls, обратные EventState.
  - `poll_events`: дренаж `SDL_PollEvent` до пустой очереди (как `SDLash_PollEvents`),
    декод [`decode_sdl_joystick_event`] (оффсеты `SDL_Event` сверены с хидерами:
    which@8, axis/button@12, hat value/state@13, axis value@16, ball xrel@16/yrel@18),
    фильтр по режиму (New оставляет controller, Old — joystick, как EventState).
  - Controller-нюансы events.c 1:1: swap осей TriggerLeft<->TriggerRight,
    `SDL_CONTROLLER_AXIS_INVALID` скипается; кнопки контроллера в C идут мимо
    `Joy_ButtonEvent` прямо в `Key_Event` — новый вариант
    `JoystickEvent::ControllerButton` + таблица `SDL_CONTROLLER_BUTTON_TO_ENGINE`
    + `controller_button_to_engine()` (вне 0..16 -> None вместо C-UB-индекса),
    в `poll_and_dispatch` — `Key_Event` при `Joy_IsActive()`.
- `sdlash_joy_init(numjoy)` — глобальный бэкенд (`OnceLock<Mutex<SdlJoystickBackend>>`,
  аналог статиков joy/gamecontroller в events.c); `sdlash_joy_init_mode(numjoy, old_api)`
  вместо `Sys_CheckParm("-sdl_joy_old_api")`.
- `QueuedJoystickBackend` (очередь в стиле W2-B030): `push_event/push_events/pending`,
  init = заданный `found` + лог вызовов, poll = дренаж в `JoystickEvent`;
  кормит ту же логику осей/deadzone. Для headless/тестов без железа.
- `joy_enable_text_input` = `SDLash_EnableTextInput` (events.c:206):
  `SDL_Start/StopTextInput`, локальный `textmode` (AtomicBool, аналог `host.textmode`,
  force-ветка его не трогает — как в C) + чистая `text_input_decision`.
  `joy_text_mode()` — чтение.
- `joy_draw_on_screen_keyboard` — пустое тело: в C тела нет, единственный вызов
  (cl_view.c) под `#if 0`; на Linux/SDL десктоп клавиатуру рисует SDL IME вне крейта.
- `in_touch_draw_text/character` — тела `0.0`: определений и вызовов в дереве нет,
  touch-рендера в крейте нет (ничего не рисует, `color` не трогает).

API-изм.: `SdlJoystickBackend` был unit-struct, теперь с полями
(`::new()`/`::default()`/`with_old_api()`, хэндлы не `Clone`); `JoystickEvent`
получил вариант `ControllerButton`. Остальной публичный API и все 15 исходных
тестов сохранены; добавлено 9 тестов (decode joy/controller, таблица кнопок,
роутинг ControllerButton, queued->deadzone, дефолты SDL-бэкенда без железа,
`text_input_decision`, touch no-op, headless smoke с dummy-видеодрайвером —
настоящий `InitSubSystem`/`NumJoysticks`/`PollEvent`). `cargo test` GREEN (24),
линковка libSDL2 подтверждена `ldd`.

## NEEDS

- Центральный cvar-реестр: заменить `JoyConfig` на настоящие `convar_t`/значения
  (включая `modified`-флаг joy_axis_binding и `extern joy_found` из .h);
  `Sys_CheckParm("-nojoy")` вместо параметра `nojoy`.
- Интеграция SDL-цикла: `SdlJoystickBackend::poll_events` дренирует всю очередь
  `SDL_PollEvent` (не-джойстик события выбрасывает). В движке владелец насоса один
  (`SDLash_PollEvents` в events.c фильтрует все типы) — при встраивании либо
  бэкенд становится тем самым насосом, либо хост декодирует свою очередь через
  публичный `decode_sdl_joystick_event`.
- `KeySink` -> реальные Key_Event/Key_IsDown (keys.c); `in_menu/in_console` ->
  CL_IsInMenu/CL_IsInConsole каждый кадр перед обработкой палочек.
- Расхождения с C ради безопасности (задокументированы в коде):
  1) не-триггерной оси в `process_trigger` — log+return (в C: button=0/thr=0,
     для JOY_AXIS_NULL — запись за границу `joyaxis[]`);
  2) `parse_axis_binding` мапит только 6 байт (C-цикл пишет joyaxesmap[6] — баг);
  3) сравнения deadzone/порогов в i64 (C: UB при INT_MIN).
- Сохранённый баг оригинала (осознанно, не чинить молча): `Joy_GetHatValueForAxis`
  для FWD-оси берёт `joy_side_key_threshold` вместо `joy_forward_key_threshold`
  (joyinput.c:191) — есть тест, фиксирующий поведение. Плюс help-текст cvar
  joy_axis_binding называет r/l наоборот против switch в FinalizeMove — за источник
  правды взят switch.
