# W3-B002 — cl_video.c → Rust (crate `w3_b002`)

Порт `xash3d/engine/client/cl_video.c` (323 строки): AVI-видеоплеер —
стартовый плейлист, кинематографик, гамма-таблица, аудиочанки для стриминга.
Крейт: package `w3_b002`, edition 2021; после REALIZATION — одна path-зависимость
`w2_b035 = { path = "../W2-B035" }` (см. ниже). `src/lib.rs` + `tests/api.rs` +
этот файл.

Важно про формат: в самом `cl_video.c` **нет** парсинга RIFF/AVI и нет Bink —
всё делегируется `AVI_*` из `common/avikit.c` (`movie_state_t`, слоты
`CIN_MAIN`/`CIN_LOGO`). Поэтому «Bink/AVI handling as in file» = ничего,
кроме faithful вызова абстракции; кодек вынесен за трейт [`AviCodec`]
(после REALIZATION — с готовыми реализациями [`TodoAviCodec`] и [`AviKitCodec`]).

## REALIZATION PASS

- **Before:** 11 заглушек todo в `TodoAviCodec` (все 11 методов трейта
  `AviCodec`); `cargo test` — 17 passed.
- **After:** 0 заглушек и 0 паник-макросов в крейте. `TodoAviCodec` —
  нейтральная реализация без декодера: инициализация `false` (как `-noavi`),
  слот никогда не активен, запросы — `false`/`None`/`0`, буферы вызывающего
  не трогаются. Новый [`AviKitCodec<S, D, C>`] — реальный адаптер поверх
  sibling-порта avikit (`w2_b035`, W2-B035).
- **Проверка перед добавлением зависимости:** API W2-B035 уже нейтрально
  (дефолты трейтов `VideoFrameDecoder`/`AudioCodecConverter` отдают ошибку
  без падений, макросов-заглушек в W2 нет) и ложится на трейт этого крейта:
  слоты `avi[2]` (`CIN_MAIN=0`/`CIN_LOGO=1`), `VideoInfo{xres,yres,duration}` ↔
  `(i64,i64,f32)`, номер кадра `(time*fps) as i64`, `WavDataLite` — подмножество
  полей `WavData`, PCM-аудиочанк настоящий. Поэтому зависимость добавлена.
- **Несовпадения API и как решены в адаптере:**
  1. Трейт `AviCodec` не несёт источник файлов → адаптер обобщён по
     `S: w2_b035::AviFileSource` и читает `read_file(filename)` по имени как
     есть. `load_into`/`media_path` из W2 сознательно не используются:
     `cl_video` передаёт уже полный дисковый путь (`FS_GetDiskPath`), а
     `media_path` дописал бы `media/` и расширение ещё раз.
  2. `AviKit::initialize(noavi)` в W2 vs `avi_initialize()` без аргументов →
     публичное поле `AviKitCodec::noavi` (default `false`); интегратор
     прокидывает туда `-noavi`.
  3. `avi_get_state` вне 0..2 (в C — UB-доступ к `avi[2]`) → сентинел
     `INVALID_MOVIE_SLOT = usize::MAX`; все операции с ним нейтральны.
  4. `filename: None`, неинициализированный кодек, ошибка чтения/разбора →
     слот сбрасывается в пустой (неактивный); неуспешное открытие не оставляет
     прежнее активное состояние. Дальше работает штатная логика `cl_video`
     (close + `false` в `SCR_PlayCinematic`).
  5. `avi_get_audio_info` заполняет только поля, которые несёт `WavDataLite`
     (`rate`/`width`/`channels`/`loop_start`/`size`); прочие поля `WavData`
     вызывающего не трогаются.
- **Bink/декод:** в `cl_video.c` Bink нет. Декод кадра — за
  `w2_b035::VideoFrameDecoder` (нейтральный дефолт → `None`), сжатое аудио —
  за `w2_b035::AudioCodecConverter` (нейтральный → аудиопоток отбрасывается
  при открытии, как сборка без USE_VFW). Конструктор
  `AviKitCodec::with_neutral_decode(source)` собирает нейтральную пару.
  Реальный Bink/DIB-декодер и ACM — будущий адаптер в W2/интеграторе,
  подмена без изменения этого крейта.
- **Тесты:** исходные 17 сохранены (в одном снят лишний `mut`), добавлено 4:
  нейтральность `TodoAviCodec`, жизненный цикл адаптера на настоящих
  AVI-байтах (собраны `w2_b035::write_avi`: info 320x240/2.0s, кадр №25 при
  t=1.0, декод инжектированным декодером, PCM-чанки, close), отказы адаптера
  (мусор вместо AVI, `filename=None`, нейтральный декодер, неинициализирован),
  и сквозной Play→Run→Draw поверх адаптера. `cargo test`: **21 passed, 0 failed**
  (`CARGO_TARGET_DIR=/tmp/opencode/real-w3b002`), без warning'ов.

## API done (12/12 функций файла — все реальные, поверх трейтов)

Статики C свёрнуты в [`CinematicPlayer`]
(`xres`/`yres`/`video_duration`/`cin_time`/`cin_frame`/`cin_audio`/
`cin_state` + `gamma_table` (clgame.ds) + function-static `last_frame=-1`).
Методы — дословные имена в snake_case:

- `scr_rebuild_gamma_table(host)` — `bound(0.5, vid_gamma, 2.3)`; `g==1` →
  тождество, иначе `(i/255)^g*255` с усечением в `u8`. Чистый хелпер:
  `rebuild_gamma_table(table, vid_gamma)`, `bound_f32` (dedup `bound()`,
  сравнениями как макрос, не `f32::clamp`).
- `scr_next_movie(cls, host, avi) -> bool` — stop-all + stop-cinematic
  безусловно; `movienum==-1` → false; пустой слот/`MAX_MOVIES` → `-1`/false;
  иначе `Cbuf_InsertText("movie %s full\n")`, `movienum++`.
- `scr_create_startup_vids(fs)` (free fn) — `STARTUP_VIDS_PATH` +
  `STARTUP_VIDS_DEFAULT` ("media/sierra.avi\nmedia/valve.avi\n").
- `scr_check_startup_vids(cls, host, avi, fs)` — гейт
  `-nointro || developer>=2 || demonum!=-1` → `movienum=-1`; нет файла →
  создать; `FS_LoadFile` NULL → ранний return **без** правки `movienum`
  (квирк C); токены `COM_ParseFile` в `cls.movies[c]` (`Q_strncpy` до 255),
  `++c > MAX_MOVIES-1` → `MsgDev(D_WARN, "Host_StartMovies: max %i movies…")`
  + break (8 токенов уже дают warning); финал: `!SV_Active && movienum!=-1
  && state!=ca_cinematic` → `movienum=0; SCR_NextMovie()`, иначе `-1`.
- `scr_run_cinematic(cls, host, avi)` — гейты state/active; видимый UI →
  close + `ca_disconnected` + memset `serveradr` + `Key_SetKeyDest(key_menu)`
  + stop-streaming + `movienum=-1` + `cin_time=0`; иначе `cin_time +=
  realframetime`, `cin_time > duration+0.1` → `SCR_NextMovie()`, иначе
  `cin_frame = GetVideoFrameNumber(cin_time)` (long→int).
- `scr_draw_cinematic(host, avi) -> bool` — `!gl_initialized || cin_time<=0`
  → false; кадр только при смене `cin_frame` (`last_frame` обновляется до
  риса), иначе `data=None, dirty=false`; всегда `R_DrawStretchRaw(0,0,
  scr_width, scr_height, xres, yres, frame, redraw)` при true.
- `scr_play_cinematic(cls, host, avi, fs, arg) -> bool` — packfile без диска
  → `MsgDev(D_ERROR, "Couldn't load %s from packfile. Please extract it\n")`;
  `AVI_OpenVideo(slot, fullpath, true, true, false)`; неактивен или нет
  VideoInfo → close+false; есть аудио → stop-all + start-streaming;
  menu off, пересборка гаммы, `state=ca_cinematic`, `cin_time=0`.
  `cin_frame`/`last_frame` не сбрасываются (как в C).
- `scr_get_audio_chunk(avi, rawdata) -> i32` — читает с `cin_audio.loop_start`,
  сдвигает его на прочитанное (`wrapping_add`).
- `scr_get_movie_info(avi) -> Option<&WavData>` — только при активном кодеке.
- `scr_stop_cinematic(cls, host, avi)` — гейт по состоянию; close,
  stop-streaming, `cin_time=0`, `ca_disconnected`, memset, menu on.
  `movienum` не трогает.
- `scr_init_cinematic(host, avi)` — `AVI_Initailize` (результат в C игнорируется),
  `cin_state = AVI_GetState(CIN_MAIN)`, гамма.
- `scr_free_cinematic(avi)` (free fn) — close `CIN_LOGO`, close `CIN_MAIN`,
  `AVI_Shutdown`. Квирк C: локальный затеняющий `cin_state`,
  глобальный слот плеера не меняется (задокументировано, сохранено).

Хелперы: `com_parse_file_tokens` (dedup `COM_ParseFile` из common.c:
пробелы/`//`-комментарии/кавычки с `\"`), `q_strncpy_movie` (255 байт).

## Трейты (stub-интерфейсы движка)

- [`ByteSource`] (FS byte-source, dedup filesystem.c): `file_exists`,
  `load_file -> Option<Vec<u8>>`, `disk_path -> Option<String>` (NULL),
  `write_text_file` (сворачивает FS_Open("w")+FS_Print+FS_Close, false =
  открыть не удалось). `use_game=false` из вызовов опущен.
- [`AviCodec`] (dedup avikit.c / `movie_state_t`): `avi_initialize`,
  `avi_shutdown`, `avi_get_state(num)`, `avi_open_video(slot, Option<path>,
  load_audio, ignore_hwgamma, quiet)`, `avi_close_video`, `avi_is_active`,
  `avi_get_video_info -> Option<(i64,i64,f32)>`, `avi_get_audio_info`,
  `avi_get_video_frame_number -> i64`, `avi_get_video_frame -> Option<Vec<u8>>`
  (owned вместо `byte*`), `avi_get_audio_chunk -> i64` (fs_offset_t).
  Слот `Option<MovieSlot>` — nullable `movie_state_t*` как в C.
- [`CinematicHost`] (dedup): vid_gamma, S_StopAllSounds/StartStreaming/
  StopStreaming, Cbuf_InsertText, UI_SetActiveMenu/IsVisible, gl_initialized,
  Key_SetKeyDest, realframetime, scr_width/height, R_DrawStretchRaw
  (collapsed signature), Sys_CheckParm, host.developer, SV_Active,
  MsgDev warn/error.

Минимальные dedup-типы: `ClsState` (cls: state/movienum/movies/demonum/
serveradr), `ConnState`, `NetAdr` (repr(C), 20 байт), `WavData`
(`buffer: Vec<u8>` вместо `byte*+size`), `MovieSlot=usize`, константы
`MAX_MOVIES=8`, `MAX_STRING=256`, `CIN_MAIN=0`, `CIN_LOGO=1`, `KEY_MENU=2`,
`qboolean=bool`.

## Кодек (после REALIZATION)

- [`TodoAviCodec`] — нейтральная реализация `AviCodec` без декодера
  (см. REALIZATION PASS выше): все методы настоящие, без заглушек и падений.
- [`AviKitCodec`] — реальный адаптер поверх `w2_b035` (W2-B035): разбор
  RIFF/AVI, слоты, frame-number, PCM-аудио настоящие; декод кадра и сжатого
  аудио — за трейтами W2 с нейтральными дефолтами.
- Остальные трейты (`ByteSource`, `CinematicHost`) — только контракты;
  реализаций в крейте нет (тесты используют свои фейки).

Сознательные отступления от C (все — UB/небезопасность, не логика):
1. `SCR_PlayCinematic` в C печатает неинициализированный `path` вместо `arg`
   при отказе пака — здесь печатается `arg`.
2. `SCR_NextMovie`: `movies[MAX_MOVIES]` в C читается за границей при
   `movienum==MAX_MOVIES`, `movies[-k]` при `movienum<-1` — здесь
   индексный гард с тем же наблюдаемым результатом (`-1`, false).
3. `AVI_GetVideoFrame` возвращает owned `Vec<u8>` (C — `byte*` в слот кодека).
4. `WavData.buffer: Vec<u8>` вместо сырого указателя.
5. Токены StartupVids при не-UTF8 байтах — `from_utf8_lossy` (C: `char*`).

## NEEDS

- Адаптер `AviCodec` поверх `w2_b035` сделан (`AviKitCodec`). Осталось на
  уровне W2/интегратора: реальный `VideoFrameDecoder` (Bink/DIB через
  DrawDib/ICDecompress) и ACM-конвертер аудио; прокинуть `-noavi` в поле
  `AviKitCodec::noavi` и источник `AviFileSource` поверх FS движка.
- Адаптеры `ByteSource` (FS) и `CinematicHost` (S_/UI_/Key_/Cbuf_/R_/Sys/
  host/cls) в главном крейте; свести dedup-типы (`ClsState`, `WavData`,
  `NetAdr`, `ConnState`, `MovieSlot`, константы) с общими определениями.
- `ClsState::default()` — нулевая инициализация C (`movienum=0, demonum=0`);
  движок обязан выставить `-1` до первого `CheckStartupVids`, как в C-ините.
- `com_parse_file_tokens` — локальный дубль `COM_ParseFile` (common.c):
  при интеграции заменить общим; `\"` внутри кавычек поддержан, прочие
  экраны — как в текущей реализации (не бит-в-бит проверено).
- `cin_state` до `SCR_InitCinematic` = `None` (C: NULL до инита);
  `SCR_DrawCinematic` в C трогает `cin_state` без проверки активности —
  здесь None уходит в кодек-трейт (None-safe обязан быть адаптер).
- Квирки, оставленные как есть (см. API): затенение в `FreeCinematic`,
  несброс `last_frame`/`cin_frame`, warning при ровно 8 токенах,
  не-трогание `movienum` при NULL-load, `movienum` не сбрасывается в `Stop`.

## Проверка

REALIZATION: `cargo test` (`CARGO_TARGET_DIR=/tmp/opencode/real-w3b002`) —
**21 passed; 0 failed; 0 ignored** (до REALIZATION — 17 passed).
`tests/api.rs` — 17 исходных фейковых тестов: гамма (identity/clamp/
g=2 усечение), NextMovie (матрица -1/пусто/advance/insert-текст),
CreateStartupVids содержимое, CheckStartupVids гейты/создание+старт/
SV-active/load-fail-квирк/max-warning+комментарии, RunCinematic
гейты/время/финиш/UI-ветка, DrawCinematic redraw-only-on-change,
PlayCinematic pack/inactive/no-info/success±audio+порядок вызовов,
GetAudioChunk сдвиг loop_start, GetMovieInfo, StopCinematic гейт,
Init/Free порядок+shadow-квирк, токенизатор; плюс 4 теста REALIZATION
(нейтральный кодек, адаптер на настоящих AVI-байтах, отказы адаптера,
сквозной Play→Run→Draw). Код отформатирован `cargo fmt`.

## REALIZATION — повторная проверка (W3-B002c)

Предыдущий realization-агент уже заменил все `todo!()` (файлы на момент
проверки стабильны, mtime не менялись); правки не перетирались, выполнена
только независимая проверка и чистка артефактов.

- Before: `grep -rn 'todo!' src/` — 11 (все методы `TodoAviCodec`).
- After: `grep -rn 'todo!' src/` — пусто, `after_todo_count=0`;
  `grep -rn 'todo!\|unimplemented!\|panic!' src/` — тоже пусто.
- Реализация: `TodoAviCodec` — нейтральные дефолты (`false`/`None`/`0`),
  `AviKitCodec<S,D,C>` — реальный адаптер поверх `w2_b035` (W2-B035,
  path-dep `../W2-B035`): RIFF/AVI-разбор, слоты, frame-number, PCM-аудио;
  декод кадра/сжатого аудио — за трейтами W2.
- Проверка: `CARGO_TARGET_DIR=/tmp/opencode/real-w3b002c cargo test` —
  **21 passed; 0 failed; 0 ignored**.
- Чистка: `target/` и `Cargo.lock` в батче удалены.
