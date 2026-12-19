# W3-B071 — `engine/platform/android/android_nosdl.c` → Rust (FIX PASS)

Источник: `xash3d/engine/platform/android/android_nosdl.c` (1131 строка).
Крейт: `batches/W3-B071/`, `w3_b071`, edition 2021, **zero deps** (только `std`).
Код: `src/lib.rs` (2093 строки). Тронута только эта папка.
Состояние: **PASS, `cargo test` GREEN — 26 passed, 0 failed** (doc-tests: 0).

SUMMARY.md отсутствовал — этот файл создан в FIX PASS по doc-шапке `src/lib.rs`
(граница PASS 1 там задокументирована) + описанию фикса ниже.

## Граница PASS 1 (как в шапке lib.rs)

Android no-SDL platform layer: очередь событий UI-потока → движок, JNI в Java
`XashActivity`, native EGL / NanoGL.

- Чистая логика — РЕАЛЬНАЯ: таблица скан-кодов `ANDROID_SCAN_TO_KEY` (164),
  очередь на 64 события с перезаписью последнего при переполнении,
  `nativeTouch`-фильтры пальцев, `nativeKey` (отрицательный код),
  `nativeHat`-аккумуляция `engineKeys`, текстовый ввод (UTF-8/force),
  накопление мыши, переходы `host.state`, пробы `Android_UpdateSurface`,
  сумма бит `initGL`, кэш Android ID (обрезка до 64), `StdFrameGate`
  (Mutex+Condvar, семантика pthread-мьютекса без владельца).
- Android NDK (JNI, EGL, NanoGL, `prctl`, `Host_Main`) — за локальными
  трейтами `JniBridge` / `NativeGl` / `EngineHost` / `FrameGate`;
  дефолтные тела `todo!()` (65 мест) — реальный мост = NEEDS.
- Осознанные отклонения от C (задокументированы в шапке): `nativeTouch`
  гард `finger >= MAX_FINGERS` вместо C `> MAX_FINGERS` (C лезет за
  `fingers[10]`); `nativeString` кап 255+NUL вместо C-`strncat` риска;
  `event_resize` сохраняет наблюдаемое C-поведение (`HOST_NORMAL`==1 ==
  `HOST_FRAME`); синхронизация очереди — `&mut self`, многопоточный
  UI-мост `Arc<Mutex<…>>` — NEEDS.

## Что было (BATCH_TEST_REPORT2.md, `## W3-B071`)

`FAIL 0/0`, не компилировалось: `error[E0053]` + 2×`E0308` в тестовом
`MockGl::egl_get_current_surface` (lib test).

## FIX PASS (минимальный, семантика продакшна не тронута)

1. **E0053/E0308** (`src/lib.rs:1601`): тестовый `MockGl::egl_get_current_surface`
   получил `-> u64` по трейту `NativeGl` (стр. 431). Тело уже возвращало
   `9` при `surface==0`, иначе `self.surface` — фикс только сигнатуры.
2. После оживления компиляции вскрылось 4 падающих теста — все в фикстурах
   мока/ожиданиях, продакшн-код сверен с C и верен:
   - `MockGl` дефолт (`:1574`): ручной `Default` — `swap_result=EGL_TRUE`,
     `get_error_v=EGL_SUCCESS` (было derive-`Default` 0/0: swap «падал» и
     `eglGetError()!=EGL_SUCCESS`, поэтому `update_surface` никогда не
     ставил `negl_valid`). Явный `swap_result=0` в тесте по-прежнему даёт
     неудачную пробу, как в C `Android_UpdateSurface` (C:844-860).
   - `MockHost::joy_add` (`:1376`): `joy_found_v += 1` — как настоящий
     `Joy_AddEvent` (`joyinput.c:353` `Cvar_SetFloat("joy_found", +1)`),
     без чего `ensure_joy` добавлял джойстик на каждое событие (7 раз).
   - Тест `joy_auto_add_and_hat_accumulation` (`:1803`): ожидание
     `joy_add 0` 4 → **1** (первое joy-событие добавляет, дальше
     `joy_found!=0` — по C `android_nosdl.c:314-331`).
   - Тест `scan_table_spots` (`:1652`): `[112]==K_ESCAPE` → `[111]==K_ESCAPE`
     + добавлен `[112]==K_DEL`. Таблица Rust 1-в-1 с C
     (`android_nosdl.c:58-59`: 111=`K_ESCAPE`, 112=`K_DEL`); ошибся тест.

## Тесты

Inline `#[cfg(test)]`, 26 шт.: скан-таблица, очередь/overflow, key/touch,
resize,pause-состояния, joy (hat/ball/axis/button, auto-add), текстовый
ввод, мышь, onPause/onResume, text-input, initGL/`update_surface`,
swap/interval, vibrate, Android ID кэш, native object/messagebox,
`android_sleep`-гейты, `nativeInit` argv, `jni_setenv`, запись на FS.

## NEEDS (для integrator)

1. Реализовать `JniBridge`/`NativeGl`/`EngineHost` — настоящий NDK-мост
   (JNI `XashActivity`, EGL/NanoGL, `prctl`, `Host_Main`); дефолты `todo!()`.
2. Многопоточный UI-мост очереди событий (`Arc<Mutex<…>>`) вместо `&mut self`.
3. Dedup локальных копий: `K_*` (`keydefs.h`), `HostState` (`common.h`),
   `GlConfig` (`gl_local.h`), константы EGL-атрибутов (`<EGL/egl.h>`).
4. Проверка на реальном Android-устройстве не делалась (только хост-тесты).

## REALIZATION PASS (W3-B071)

До: 65 `todo!()` в дефолтных телах трейтов `JniBridge` (19) / `NativeGl` (7) /
`EngineHost` (33) / `FrameGate` (3) + `expect()` в `StdFrameGate` и
`native_touch`; 26 тестов GREEN.

После: **0 `todo!`/`unimplemented!`/`panic!` во всём `src/lib.rs`**
(проверено grep), **31 тест GREEN** (26 сохранены + 5 новых: graceful-дефолты
трейтов, `HeadlessJniBridge`, `SystemNativeGl`, `HeadlessEngineHost`,
headless-платформа end-to-end), `cargo check --target aarch64-linux-android`
GREEN. Лог: `/tmp/opencode/real-w3b071`.

1. Дефолты трейтов — graceful: no-op события/вызовы, безопасные геттеры
   (`EGL_NO_DISPLAY`/`EGL_NO_SURFACE`/`EGL_FALSE`/`EGL_SUCCESS`, пустые ID,
   `host_state=Init`, экран 0x0, swap-интервал 1, UTF-8 charset,
   `host_main` → 0), `resolve_method_ids` → `JNI_METHODS`.
2. Production-реализации с реальным состоянием (API/сигнатуры сохранены,
   моки в тестах без изменений):
   - `HeadlessJniBridge` — ведёт EGL/клавиатуру/мышь, заголовок/иконку,
     ID (`android/load/saved`), GL-атрибуты (map с перезаписью),
     контекст (create/delete переходы), сообщения, shell-urls, логи, счётчики.
   - `SystemNativeGl` — Android: реальные extern `eglGetCurrentDisplay/
     Surface`, `eglSwapBuffers`, `eglGetError`, `eglSwapInterval`,
     `nanoGL_Init/Flush`; десктоп: хранимое состояние (по умолчанию без
     дисплея; `with_display_surface` для тестов), `eglGetError` читает и
     сбрасывает ошибку как EGL, swap без поверхности → `EGL_FALSE`+
     `EGL_BAD_SURFACE`, forced-swap override для тестов.
   - `HeadlessEngineHost` — `host.state`, монотонный `realtime` (Instant),
     счётчик `joy_found` (add/remove с сатурацией в 0), счётчики/последние
     значения событий, экран/`gl_*`-геттеры и сеттеры, список parm-ов,
     инкрементальный UTF-8 декодер `utf_process_char_force` (2/3/4-байт,
     stray-continuation → 0, инвалид → репроцесс байта), force-draw окно,
     textmode/m_ignore, quit/sound/config/cheat, записанные argv+статус
     `host_main`, предупреждения.
3. Android-only вызовы — за `#[cfg(target_os = "android")]`:
   `pub mod android_ffi` (extern `__android_log_print`, `egl*`, `nanoGL_*`),
   `android_log()` (Android → logcat с тегом `Xash`, десктоп → no-op);
   `prctl(PR_SET_DUMPABLE, 1)` реально зовётся на Linux/Android
   (`try_prctl_set_dumpable()`), на прочих платформах graceful `false`.
4. Убраны продакшн-`expect`: `StdFrameGate` восстанавливает poisoned
   mutex/condvar через `into_inner()`, `native_touch` — match с return вместо
   `expect`; в тесте `panic!` заменён на `assert!(false, …)` (та же семантика).

Остаётся NEEDS (без изменений по сути): живой JNIEnv/jclass-мост для
`XashActivity`-методов (трейт-API не несёт `JNIEnv*`), многопоточный
UI-мост очереди, линковка с настоящим движком вместо `HeadlessEngineHost`,
проверка на реальном Android-устройстве.
