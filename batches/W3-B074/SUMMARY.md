# W3-B074 — platform/android/snd_opensles.c (309 строк)

Android OpenSL ES бэкенд (`#if XASH_SOUND == SOUND_OPENSLES`): динамический
`dlopen("libOpenSLES.so")` + `dlsym`, цепочка engine → output mix →
audio player (buffer queue, 2 буфера, стерео 16 бит, 44.1 кГц), колбэк
двух половин DMA-буфера, pthread-мьютекс вокруг рисования.

## REALIZATION (W3-B074)

Before: все 21 метод трейта `OpenSlEsPlatform` — `todo!()`-дефолты,
`OpenSlEsStub` паниковал на любом вызове, 23 теста (1 — на панику
стаба). Константы локаторов/формата в PASS 1 были приблизительные.
After: 0 `todo!()`/`unimplemented!()` в `src/` (проверено grep);
конкретный [`OpenSlEsNativePlatform`] (алиас `RealOpenSlEsPlatform`),
`OpenSlEsStub` сохранён как пустой impl (unit-struct и `Copy` из
PASS 1 на месте); дефолты трейта — нейтральные inert-ответы;
29 тестов, все зелёные на desktop; Android-ветка компилируется
под `aarch64-linux-android`.

Дефолты трейта (все 21): Result-методы (15 шт., шаги init) →
`Err(ERR_*)` своей точной C-строкой (`dlopen_lib` → `"dlopen for
libOpenSLES.so"`, ..., `register_callback` →
`"bufferQueue->RegisterCallback"`); void-методы (6 шт.:
`enqueue`/`set_play_state`/`clear_buffer_queue`/`destroy_*`) →
пустой no-op без паник. `OpenSlEsStub` = пустой impl на этих
дефолтах.

`OpenSlEsNativePlatform`, колонки: **Android**
(`#[cfg(target_os = "android")]`, реальные extern-вызовы в
`libOpenSLES.so`) / **desktop** (`#[cfg(not(target_os = "android"))]`,
логика без вызовов: Result → та же `Err(ERR_*)`, void → запись
наблюдаемого состояния):

| метод | Android | desktop |
|---|---|---|
| `dlopen_lib` | `dlopen("libOpenSLES.so", RTLD_LAZY)` (extern, `#[link(name="dl")]`); null → `Err(ERR_DLOPEN)`, иначе handle + `loaded` | `Err(ERR_DLOPEN)` |
| `resolve_sl_create_engine` | `dlsym(handle,"slCreateEngine")` → `Option<SlCreateEngineFn>`; null → `Err(ERR_RESOLVE_CREATE_ENGINE)` | `Err(ERR_RESOLVE_CREATE_ENGINE)` |
| `resolve_iid_engine` | `dlsym(handle,"SL_IID_ENGINE")` → указатель на GUID; null → `Err(ERR_RESOLVE_IID_ENGINE)` | `Err(ERR_RESOLVE_IID_ENGINE)` |
| `resolve_iid_play` | `dlsym(handle,"SL_IID_PLAY")`; null → `Err(ERR_RESOLVE_IID_PLAY)` | `Err(ERR_RESOLVE_IID_PLAY)` |
| `resolve_iid_bufferqueue` | `dlsym(handle,"SL_IID_BUFFERQUEUE")`; null → `Err(ERR_RESOLVE_IID_BUFFERQUEUE)` | `Err(ERR_RESOLVE_IID_BUFFERQUEUE)` |
| `sl_create_engine` | `pslCreateEngine(&engine_obj,0,NULL,0,NULL,NULL)`; не SUCCESS/null-obj → `Err(ERR_SL_CREATE_ENGINE)` | `Err(ERR_SL_CREATE_ENGINE)` |
| `engine_realize` | `(*engine_obj)->Realize(engine,SL_BOOLEAN_FALSE)` (слот 0 у SLObjectItf); → `Err(ERR_ENGINE_REALIZE)` | `Err(ERR_ENGINE_REALIZE)` |
| `engine_get_interface_engine` | `(*engine_obj)->GetInterface(engine,*SL_IID_ENGINE,&engine_itf)` (слот 3); → `Err(ERR_ENGINE_GET_INTERFACE_ENGINE)` | `Err(ERR_ENGINE_GET_INTERFACE_ENGINE)` |
| `create_output_mix` | `(*engine_itf)->CreateOutputMix(engine,&mix,0,NULL,NULL)` (слот 7 у SLEngineItf); → `Err(ERR_CREATE_OUTPUT_MIX)` | `Err(ERR_CREATE_OUTPUT_MIX)` |
| `output_mix_realize` | Realize(outputMix); → `Err(ERR_OUTPUT_MIX_REALIZE)` | `Err(ERR_OUTPUT_MIX_REALIZE)` |
| `create_audio_player` | собирает FFI `SLDataLocator_BufferQueue`+`SLDataFormat_PCM` (u32-поля, bits из конфига расширены) и `SLDataLocator_OutputMix`+NULL-format sink; `CreateAudioPlayer(engine,&player,&source,&sink,1,&[SL_IID_BUFFERQUEUE],&[TRUE])` (слот 2); → `Err(ERR_CREATE_AUDIO_PLAYER)` | запоминает `last_source`/`last_sink`, `Err(ERR_CREATE_AUDIO_PLAYER)` |
| `player_realize` | Realize(player); → `Err(ERR_PLAYER_REALIZE)` | `Err(ERR_PLAYER_REALIZE)` |
| `player_get_interface_bufferqueue` | GetInterface(player,SL_IID_BUFFERQUEUE,&bq); → `Err(ERR_PLAYER_GET_INTERFACE_BUFFERQUEUE)` | `Err(ERR_PLAYER_GET_INTERFACE_BUFFERQUEUE)` |
| `player_get_interface_play` | GetInterface(player,SL_IID_PLAY,&play); → `Err(ERR_PLAYER_GET_INTERFACE_PLAY)` | `Err(ERR_PLAYER_GET_INTERFACE_PLAY)` |
| `register_callback` | `(*bq)->RegisterCallback(bq,buffer_queue_trampoline,self)` (слот 3); не SUCCESS → `Err(ERR_REGISTER_CALLBACK)`, иначе `callback_registered` | `Err(ERR_REGISTER_CALLBACK)` |
| `enqueue` | `(*bq)->Enqueue(bq,data,len)` (слот 0), результат игнорируется как в C; null-интерфейс → no-op | запись в `enqueued` (Android байты не хранит) |
| `set_play_state` | `(*play)->SetPlayState(play,PLAYING=3/STOPPED=1)` (слот 0), результат игнорируется | `play_state = Some(state)` |
| `clear_buffer_queue` | `(*bq)->Clear(bq)` (слот 1), результат игнорируется | `clear_calls += 1` |
| `destroy_player` | `(*player)->Destroy(player)` (слот 6), затем obj/bq/play=null, `callback_registered=false` | флаг + null-обнуление |
| `destroy_output_mix` | `(*outputMix)->Destroy(outputMix)` | флаг + null-обнуление |
| `destroy_engine` | `(*engine)->Destroy(engine)`; `dlclose` нет (как в C) | флаг + null-обнуление |

Колбэк: трамплин `buffer_queue_trampoline` вместо C
`SNDDMA_Android_Callback`. Интегратор до `snddma_init` зовёт
`link_callback_sound(&mut OpenslesSound)` (аналог C-глобалов
`dma`/`snddma_android_pos`/`snddma_android_size`); трамплин с
аудио-потока гоняет `OpenslesSound::snddma_android_callback`
(тот сдвигает половины и зовёт настоящий `enqueue`), без линковки
только считает вызовы (`callback_calls`); реэнтерабельность
подавляется флагом `in_callback`. На десктопе трамплин тестируется
прямым вызовом с живым контекстом.

### FFI / evidence

- Типы сверены по заголовку из установленного NDK r25c на этой
  машине: `/mnt/data/android-ndk-r25c/toolchains/llvm/prebuilt/
  windows-x86_64/sysroot/usr/include/SLES/OpenSLES.h` —
  `SLresult`/`SLboolean` = u32; `SLInterfaceID` — указатель на
  16-байтный GUID; `SLObjectItf`/`SLEngineItf`/`SLBufferQueueItf`/
  `SLPlayItf` — `const Itf_* * const *`; порядок слотов vtable
  (Object: Realize 0, GetInterface 3, Destroy 6; Engine:
  CreateAudioPlayer 2, CreateOutputMix 7; BufferQueue: Enqueue 0,
  Clear 1, RegisterCallback 3; Play: SetPlayState 0) взят оттуда
  же. `SLDataFormat_PCM` — 7×u32; layout-тесты на десктопе
  (16/8/28/16/16/16 байт на 64 бита).
- Исправлены числовые константы PASS 1 по этому хедеру:
  `SL_DATALOCATOR_BUFFERQUEUE` 1→**6**, `SL_DATALOCATOR_OUTPUTMIX`
  2→**4**, `SL_DATAFORMAT_PCM` 1→**2** (MIME=1), 
  `SL_BYTEORDER_LITTLEENDIAN` 1→**2** (BIGENDIAN=1); добавлены
  `SL_BOOLEAN_FALSE/TRUE` (0/1), `SL_PLAYSTATE_STOPPED/PLAYING`
  (1/3). Имена и сигнатуры сохранены; конфиги
  `pcm_source_config`/`output_mix_sink` теперь несут верные
  значения (тесты констант — символьные + новый числовой тест).
- `dlopen`/`dlsym` объявлены extern только под
  `#[cfg(target_os = "android")]` с `#[link(name = "dl")]`
  (в C — `<dlfcn.h>`); других внешних символов нет: всё остальное
  резолвится из `libOpenSLES.so` в рантайме, как в оригинале.

### Проверка

```
CARGO_TARGET_DIR=/tmp/opencode/real-w3b074 cargo test
  → 29 passed; 0 failed (было 23; panic-тест стаба заменён на
    inert-дефолты + 6 новых: точные Err десктопной платформы,
    graceful init-false на dlopen, void-методы, трамплин колбэка,
    числовые константы NDK, FFI-layout; остальные тесты PASS 1
    сохранены как есть)
CARGO_TARGET_DIR=/tmp/opencode/real-w3b074-android cargo check --target aarch64-linux-android
  → Finished (Android extern-ветка компилируется)
CARGO_TARGET_DIR=/tmp/opencode/real-w3b074-android cargo check --tests --target aarch64-linux-android
  → Finished
```

Линковка/запуск android тест-бинаря не делалась: нужен NDK-линкер
из окружения интегратора; `cargo check` по rlib доказывает
компиляцию cfg-ветки. Варнинги — только предсуществующие
5× naming (`SOUND_*`). Артефакты только в `/tmp/opencode/real-w3b074*`,
в крейт `target/` не создан.

## API готово (реально, `src/lib.rs`)

- Состояние [`OpenslesSound`]: C-глобалы `snddma_android_*` (указатели
  объектов → `has_engine/has_output_mix/has_player`, `pos`, `size`), extern
  `dma`/`paintedtime`, статики `buffers`/`oldsamplepos` из
  `SNDDMA_GetSoundtime`, флаг мьютекса. Методы 1-в-1 с C:
  `snddma_init` / `snddma_android_init`, `s_activate`,
  `snddma_android_callback`, `snddma_get_dmapos`, `snddma_get_soundtime`,
  `snddma_begin_painting` / `snddma_submit`, `snddma_shutdown`,
  `s_print_device_name`.
- Инициализация поверх трейта: точный порядок шагов C и цепочка ошибок
  C-строками (`ERR_*`: от `"dlopen for libOpenSLES.so"` /
  `"resolve SL_IID_PLAY"` до `"bufferQueue->RegisterCallback"` /
  `"malloc"`); флаги объектов выставляются по мере создания — при
  падении посреди цепочки `snddma_init` зовёт shutdown и разрушает уже
  созданное, как в C. Арифметика: `s_samplecount==0` → 4096,
  `dma.samples = n*2`, `size = samples*2`, буфер `size*2`,
  `sampleframes = samples/2`, `width=2`, `samplepos=0`, `pos=0`,
  `initialized=true`, в конце `S_Activate(true)`.
- `pcm_source_config(freq)` / `output_mix_sink()` — чистая сборка
  `SLDataSource`/`SLDataSink`: локаторы, `numBuffers=2`, каналы=2,
  `samplesPerSec=freq*1000`, 16 бит (=containerSize),
  маска `FRONT_LEFT|FRONT_RIGHT`, little-endian, sink без формата.
- `buffer_layout(samplecount)` / `effective_samplecount` — чистая
  раскладка; `None` ⇔ C-вариант `"malloc"` (отрицательный/переполнение).
- `S_Activate`: неинициализированный DMA → выход без вызовов; иначе
  зануление всего двойного буфера → enqueue первой половины → PLAYING;
  либо STOPPED → Clear.
- Колбэк: lock → enqueue **второй** половины снимком до копирования
  (в C именно так: enqueue раньше memcpy, очередь получает старые
  данные) → `second = first` → зануление первой → `pos += dma.samples`
  → unlock.
- `GetDMAPos` возвращает `snddma_android_pos` (не `dma.samplepos` — в
  отличие от null-бэкенда W3-B034); `GetSoundtime` — wrap-счётчик
  `buffers`, сброс при `paintedtime > 0x40000000` (+`S_StopAllSounds`),
  wrapping-арифметика вместо C-UB.
- `Shutdown`: порядок destroy player → outputMix → engine только для
  созданных, освобождение буфера, логи. Квирк C сохранён: `initialized`
  в shutdown **не** сбрасывается.
- Хуки движка — трейты [`EngineHooks`] (`Msg`/`MsgDev`/`S_StopAllSounds`,
  пустые дефолты, `()` — no-op) и [`OpenSlEsPlatform`] (см. ниже); все
  точные строки логов/ошибок — константы `MSG_*`/`ERR_*`.

## API — стабы — superseded REALIZATION-проходом выше

- Все методы трейта [`OpenSlEsPlatform`] (21 шт.): `dlopen_lib`,
  `resolve_*` (4), `sl_create_engine`, `engine_realize`,
  `engine_get_interface_engine`, `create_output_mix`,
  `output_mix_realize`, `create_audio_player`, `player_realize`,
  `player_get_interface_bufferqueue`, `player_get_interface_play`,
  `register_callback`, `enqueue`, `set_play_state`,
  `clear_buffer_queue`, `destroy_player`, `destroy_output_mix`,
  `destroy_engine`. Дефолты — `todo!()`; [`OpenSlEsStub`] — готовый
  стаб для десктопа (любой вызов паникует).
- На десктопном Linux настоящего `libOpenSLES.so` нет — интегратор
  пишет Android-реализацию трейта (dlopen/dlsym/интерфейсы по
  `SLES/OpenSLES.h`) и передаёт её в `snddma_init`/колбэк/активацию.

## Типы (dedup)

- `snd_format_t`/`dma_t`/`qboolean`-эквиваленты — минимальные локальные
  копии `sound.h` (помечены `dedup` в коде), константы `SOUND_*`/
  `SOUND_DMA_SPEED=44100`, уровни `D_*` из `common.h` — тоже dedup.
- У локального `dma_t` `buffer: Vec<u8>` вместо `byte*`
  (null ↔ `is_empty()`, `has_buffer()`), `initialized: bool` вместо
  `qboolean`; `#[repr(C)]`-layout `dma_t` здесь не повторяется
  (в отличие от W3-B034, где поле — сырой указатель).

## Отличия от C (осознанные)

- Мьютекс — флаг состояния без блокировки: `BeginPainting` лочит,
  `Submit` анлочит, колбэк лочит/анлочит вокруг своей работы; повторный
  lock и unlock без lock не дедлочат/не UB, а просто переключают флаг.
- Короткий буфер (< `2*size`) в колбэке: выход после lock/unlock без
  enqueue (в C — выход за массив/UB).
- Переполнения `i32` (`pos`, `samples`, `buffers`, soundtime) —
  wrapping; в C — UB.
- `snddma_init` принимает `samplecount` параметром (значение
  `s_samplecount->integer` у интегратора) вместо чтения конвара;
  `hwnd` сохранён в сигнатуре и игнорируется, как в C.
- `play_state` в state — зеркало последнего `SetPlayState` (в C
  хранится только сам интерфейс).

## NEEDS

- ~~Android-адаптер [`OpenSlEsPlatform`]: `dlopen`/`dlsym`/реальные
  интерфейсы `SLES/OpenSLES.h`; сверить числовые константы~~ — сделан
  в REALIZATION (`OpenSlEsNativePlatform`, константы сверены с NDK
  r25c хедером и исправлены: локаторы 6/4, PCM=2, LE=2).
- Реальный pthread/`std::sync::Mutex` на стороне адаптера: колбэк
  OpenSL приходит с аудио-потока, `BeginPainting`/`Submit` — с
  главного; флаг в текущем виде потокобезопасности не даёт.
- Интеграция: кто хранит `OpenslesSound`, откуда берётся
  `s_samplecount` и `paintedtime` (владелец — `s_main.c`), вызовы
  `S_Activate(false)` при потере фокуса (в оригинале ветка
  `s_globalfocus` закомментирована), dedup типов `dma_t`/`snd_format_t`
  с остальными звуковыми батчами (W3-B030/W3-B034) при слиянии в общий
  движок.
- Проверка на устройстве Android с настоящим OpenSL ES — не делалась
  и в REALIZATION (только `cargo check` под aarch64-linux-android +
  unit-тесты на фейках/десктопной ветке конкретной платформы).

## FIX PASS (W3-B074, E0369 из BATCH_TEST_REPORT2.md)

- PASS1 уже был на месте (`src/lib.rs`, 1359 строк) — не переписывался.
- Ошибка: `OpenslesSound` имеет `#[derive(PartialEq)]`, но поле
  `dma: dma_t` его не имело → E0369 на `==` для `dma_t`.
- Фикс (1 строка, `src/lib.rs:179`): `dma_t` добавлен `PartialEq` в derive:
  `#[derive(Debug, Clone, PartialEq, Default)]`. Все поля поддерживают
  сравнение (`i32`, `Vec<u8>`, `bool`, `snd_format_t` с уже имеющимся
  `PartialEq`), семантика — по-полевое равенство, как требовал derive у
  `OpenslesSound`; поведение остального кода не изменено.
- Проверка: `cargo test` GREEN — 23 passed, 0 failed, 0 ignored
  (doc-tests: 0). Предупреждения только предсуществующие (5× naming).
