# W2-B030 — `xash3d/engine/client/input.c` (983) + `input.h` (58) → Rust (`w2_b030`, edition 2021, zero deps)

> **REALIZATION (W2-B030)**: платформенные трейты получили реальные реализации — replayable-очереди `Queued*` (headless-тестируемые) и SDL2 FFI-поллер `Sdl2PlatformInput` под `PlatformInput`. Дефолты `todo-плейсхолдеров` убраны полностью (см. раздел REALIZATION ниже).

## Файлы
- `Cargo.toml` — package `w2_b030` (без изменений; SDL2 линкуется через `#[link(name="SDL2")]`, как в W3-B076, крейт-зависимостей нет).
- `src/lib.rs` (2972 строки, из них ~1180 — unit-тесты) — порт целиком + REALIZATION платформ.
- `tests/api.rs` — интеграционные тесты публичного API (7).
- `SUMMARY.md` — этот файл.
- Трогалась только директория `batches/W2-B030/`.

## API done (реальное, без заглушек)
Структура: глобалы C как поля `pub struct InputSystem` (`mouse_cursor/active/initialized/suspended/old_button_state/buttons`, `last_pitch/last_yaw`, `evdev`, статики `activate_old_state`, `ignore_warp`, `joy_move_flags = T|S`).

Чистая логика (дословно по C):
- `SCAN_TO_KEY: [i32;128]` — таблица из input.c байт-в-байт (128 элементов; проверено скриптом-парсером оригинала).
- `host_map_key(key)` = `Host_MapKey`: `modified=(key>>16)&255`, `>127→0`, bit24=extended; не-extended навигация→KP-варианты, extended: PAUSE→KP_NUMLOCK, 0x0D→KP_ENTER, 0x2F→KP_SLASH, 0xAF→KP_PLUS.
- Константы `K_*` (51 шт. из keydefs.h, помечены dedup), `PITCH/YAW/ROLL`, флаги `JOY_F/B/L/R/T/S`.
- `MouseConfig` с дефолтами cvar'ов C: `m_enginesens=0.3`, `m_pitch/m_yaw=0.022`, `m_ignore=false` (desktop; Android-вариант "1" — у интегратора), `cl_*speed=400`.
- Методы (23): `startup_mouse` (dedicated/`-noenginemouse` гарды, `buttons=8`), `init`, `shutdown`, `set_cursor`, `toggle_client_mouse` (все ветки SDL-граба/warp/relative + background-map quirk), `activate_mouse` (suspended/re-init поток menu-windowed), `deactivate_mouse`, `mouse_move`, `mouse_event` (game-ветка: warp-зона, ignore-warp цикл, `return` до button-edges; menu-ветка: edges через синк).
- `mouse_button_edges(mstate, old, buttons)` — чистое ядро цикла кнопок; quirks сохранены: ключи подряд `K_MOUSE1+i` (241,242=K_MOUSE3,243=K_MOUSE2…), биты ≥ buttons игнорируются, `old` хранит полный mstate.
- `joy_append_move(cmd, fwd, side, sink) -> JoyMoveOutcome` — пороги `>0.7/<-0.7`, `>0.9/<-0.9` (граничные равенства флаг не трогают), stop-пары T/S, дубли `-forward/-moveleft/-moveright` при нуле (quirk C), команды в C-порядке исполнения через `InputSink::execute_string`.
- `KButton` (dedup: shape `kbutton_t` из common/kbutton.h, уже портирован в W0-B003) — edge-трекер с 2 слотами источников: `key_down/key_up/is_down/clear`, второй источник держит кнопку после отпускания первого.
- Математика чувствительности (accel): нелинейной кривой в C нет — `sensitivity_factor(fov)=fov/90`, `mouse_look_delta`: `dpitch=dy*m_pitch*sens`, `dyaw=-dx*m_yaw*sens` (yaw инвертирован). Тесты проверяют линейность (×2 движение/×2 fov = ×2 угол).
- `apply_look_filter` — `(last+x)/2` с обновлением last только при включённом фильтре (C-семантика).
- `bound_pitch` — clamp ±90.
- `engine_append_move` (чистое ядро, `frametime` в C не используется): гарды `has_look_event/key_dest/paused/intermission/!active`, прямой engine-mouse вклад до joy, суммирование joy+touch, `joy_append_move`, `evdev_move`, look_filter, `view += dyaw/dpich*sens`, clamp pitch.
- `host_input_frame` (чистое ядро): look/move-события при has_look_event+key_game, `cbuf_execute`, Restart→Frame, не-Frame→deactivate, paused&&game&&!fullscreen→deactivate, иначе activate+mouse_move.
- evdev-чистая часть: `EvdevState` (5 устройств, fds/paths/grab/grabtime/x/y), `ev_has_bit`, `evdev_device_qualifies` (дерево решений autodetect после ioctl'ов), `evdev_setup/open_device/close_device` (лимит 5, дубль по пути, close по индексу/path со сдвигом; `q_isdigit` целиком-цифровая строка), `evdev_set_grab` (escape-up+clear, `grabtime=realtime+0.5`, ungrab-список fd), `evdev_frame` (RelX/RelY накопление, колесо `>0→MWHEELDOWN` иначе `MWHEELUP` включая 0 — quirk, BTN_LEFT/MIDDLE/RIGHT→mouse1/3/2 только в key_game, накопление `x+=-dx*m_yaw, y+=dy*m_pitch`, grab-истечение, double-count dx между устройствами — quirk), `evdev_move` (drain в yaw/pitch).

Типы из input.h: `KeyName`+алиас `keyname_t` (таблица keynames[] живёт в keys.c — только тип, extern в C), `XashCursor` (непрозрачный хэндл, dedup SDL_Cursor*/void*).

## REALIZATION (W2-B030): платформа за трейтами — реальная

Было: 17 паникующих дефолтов на трёх трейтах (8 `PlatformInput` + 6 `EvdevPlatform` + 3 `MoveProviders`), голый интегратор падал на любом поллинге. Стало:

- **Дефолты трейтов нейтральные** (как оконные дефолты W3-B076): `mouse_state`/`relative_mouse_state` → (0,0); warp/show/cursor/relative/grab → no-op; `wnd_proc` → 0; evdev `open_device` → None, `read_events` → пусто, прочее no-op; joy/touch → (0,0,0,0). `UnsupportedPlatform` сохранён (алиас `NullPlatform`) и теперь молчит вместо паники.
- **`QueuedPlatformInput`** (`PlatformInput`): replayable-очередь [`QueuedPlatformEvent`] (`MouseMove/MouseMotion/MouseButton/Warp/ShowCursor/SetRelativeMode/SetWindowGrab`), которую кормит вызывающий (`push_event(s)`, `with_events`). `poll_events()` применяет события к состоянию (абсолютная позиция, маска кнопок, курсор, grab/relative-режимы); `mouse_state` = позиция после дренирования очереди, `relative_mouse_state` = накопленная дельта с последующим сбросом (SDL-семантика «с прошлого вызова»), warp позицию не относит в relative-аккум. Плюс лог warp/wndproc и чистая логика `wnd_proc`: `decode_wnd_proc`/`wndproc_coords`/`wndproc_wheel_delta` разбирают WM_MOUSEMOVE/LBUTTON/RBUTTON/MBUTTON (позиция+кнопки) и WM_MOUSEWHEEL (дельта в старший short wparam, аккумулятор `wheel_delta`), координаты — знаковые i16 из lparam.
- **`Sdl2PlatformInput`** (`PlatformInput`, алиас `RealSdlPlatformInput`): живой SDL2 FFI-поллер в стиле `RealSdlEvents` из W3-B076 — модуль `sdl2_ffi`, `#[link(name="SDL2")] extern "C"`, хэндл окна `usize` (0 = окна нет → warp/grab no-op guard'ами). Методы: `SDL_GetMouseState`, `SDL_GetRelativeMouseState`, `SDL_WarpMouseInWindow`, `SDL_ShowCursor`, `SDL_SetCursor` (XashCursor.0 как `SDL_Cursor*`, 0 = NULL force-redraw), `SDL_SetRelativeMouseMode`, `SDL_SetWindowGrab`. `wnd_proc` у SDL нет — сообщение декодируется чистой логикой и игнорируется (возврат 0), задокументировано.
- **`QueuedEvdevPlatform`** (`EvdevPlatform`): fd-очередьи событий (`push_event(s)` по fd, `read_events` вычитывает досуха, неизвестный fd → пусто), fd выдаёт сам от 100 (повторный open пути — тот же fd), `deny_path` → open=None, `grab_device` только для открытых fd (лог/состояние, `is_grabbed`), `close_device` снимает очередь+grab (повторный — no-op). `autodetect` открывает кандидатов вызывающего (`add_candidate(path, qualifies)` — результат его ioctl-проб через `evdev_device_qualifies`) в порядке добавления, пропуская неqualifying/дубли/deny и соблюдая лимит `MAX_EVDEV_DEVICES`, заполняя `EvdevState` (fds/paths/devices).
- **`QueuedMoveProviders`** (`MoveProviders`): очереди joy/touch-сэмплов `(forward, side, yaw, pitch)`; `joy_finalize_move`/`touch_get_move` отдают по одному сэмплу, пустая очередь → нули (без повтора последнего); `joy_init` ставит флаг. Счётчики опросов для тестов.
- `InputSink` (Key_Event/Cmd_ExecuteString/Key_ClearStates/Cbuf_Execute) и `ClientMouse` (clgame.dllFuncs.*, VGUI/UI-курсор) — дефолты по-прежнему no-op: это движковые колбэки, не платформа; логика их вызовов в методах настоящая, фейки в тестах её записывают.

## Тесты
`cargo test` в `batches/W2-B030/`: **66 passed, 0 failed** (59 unit в `lib.rs` + 7 интеграционных в `tests/api.rs`, 0 doc), без ворнингов; паникующих плейсхолдеров в src/tests не осталось. Покрытие прежнее (scan/host_map_key, accel/look_filter, kbutton, mouse edges и warp-ignore цикл, joy-пороги 0.7/0.9 и stop-дубли, startup/activate/toggle, engine_move/host_frame, evdev frame/open/close) плюс REALIZATION: queued-платформа (replay событий, SDL-relative сброс, warp без relative, курсор/grab, button-маска), wndproc-декод (move/кнопки/колесо ±120/отрицательные координаты), queued-evdev (deny/дубль-fd/read-досуха/grab только открытых/close, autodetect только qualifying без дублей с лимитом), queued-провайдеры (порядок сэмплов, пусто→нули без повтора, счётчики), SDL-поллер без окна (guard'ы warp/grab не падают; живые SDL-вызовы в тестах не дёргаются), сквозной путь очередь→`engine_append_move_from_platform`.

## NEEDS (интегратору)
- **dedup**: константы `K_*`/`PITCH/YAW/ROLL` — сверить с keydefs/mathlib батчами при сборке движка; `KeyDest`/`HostState` — с common.h; `KButton` — с `kbutton_t` из W0-B003 (не плодить третью копию); `UserCmd`/`ViewState` — минимальные, заменить полными `usercmd_t`/`cl`+`refdef`; таблица `KEYNAMES` — из keys.c; `KeycodeFromEvdev` — из `input_evdevkey.c` (mapper-колбэк в `evdev_frame`).
- SDL-поллер готов (`Sdl2PlatformInput`): интегратору создать окно (`SDL_CreateWindow`), передать `SDL_Window*` через `with_window`/`set_window`. Для replay/тестов — `QueuedPlatformInput`.
- Evdev: живое `/dev/input` (open/read/ioctl EVIOCGBIT-пробы → кандидаты для `autodetect`, 24-байтные input_event → `EvdevRawEvent` очередями `QueuedEvdevPlatform`) интегратор поставляет сам; autodetect/open/read/grab/close-логика и лимиты уже в queued-реализации.
- Подключить живые `MoveProviders` (Joy_*/Touch_* из joyinput.h/touch.h) и `ClientMouse`/`InputSink` к реальным подсистемам движка; зарегистрировать cvar'ы (`m_ignore`, `m_enginemouse`, `m_enginesens`, `m_pitch`, `m_yaw`, `look_filter`, `cl_*speed`) вместо дефолтов `MouseConfig`.
- Сохранить quirks C при интеграционных правках: `K_MOUSE1+i` подряд (MOUSE2/MOUSE3 переставлены в keydefs), дубли stop-команд в joy, wheel-0 → MWHEELUP, multi-device double-count в evdev, `last*` look_filter не обновляется при выключенном фильтре.
