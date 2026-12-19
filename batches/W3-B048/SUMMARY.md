# W3-B048 — snd_mp3.c → Rust (PASS 1)

Источник: `xash3d/engine/common/soundlib/snd_mp3.c` (274 строки).
Крейт: `batches/W3-B048/` (`w3_b048`, edition 2021, zero deps, `src/lib.rs`).

## API done (real glue)

Все 5 C-функций из snd_mp3.c, с C-именами (+ snake_case алиасы):

- `Sound_LoadMPG` — целиком: проверка `filesize < FRAME_SIZE`, create_decoder,
  feed_mpeg_header (первые `FRAME_SIZE` байт), расчёт `sound.size =
  channels*rate*2*(playtime/1000)`, цикл декомпрессии с добором чанков по
  `FRAME_SIZE` от `pos`, копирование в PCM-буфер, `samples`, close_decoder.
  Сохранены C-квирки: `bytesWrite += outsize` (не обрезанный `size`),
  `outsize==0 && MP3_OK` = вечный цикл, break при EOS посреди файла всё равно
  возвращает `true`.
- `Stream_OpenMPG` — FS_Open через замыкание, create/open_mpeg_stream,
  все ветки отказа (файл/декодер/заголовок) с закрытием.
- `Stream_ReadMPG` — реальная логика `temp`/`pos`/`buffsize`: остаток
  прошлого фрейма отдаётся через `temp[buffsize..]`, новый фрейм читается
  только при `buffsize==0`. Сохранён квирк C: на EOS возвращает `0`,
  выбрасывая уже записанное в этом вызове; `need==0` декодирует и теряет фрейм.
- `Stream_SetPosMPG` — `set_stream_pos != -1` → сброс `buffsize`, возврат 1/0.
- `Stream_GetPosMPG`, `Stream_FreeMPG` (+ идемпотентный `MpgStream::close`
  с NULL-проверками `ptr`/`file` как в C).

Константы: `FRAME_SIZE=32768`, `OUTBUF_SIZE=8192`, `MP3_OK/ERR/NEED_MORE`,
`WF_PCMDATA=1`, `WF_MPGDATA=2`.

dedup (минимальные локальные копии, каноника в engine-крейте):
`WavInfo` (libmpg.h `wavinfo_t`), `SoundLib` (soundlib.h `sndlib_t`, только
используемые поля; глобал `sound` стал параметром `&mut`), `MpgStream`
(soundlib.h `stream_s`, MPG-подмножество; `ptr`/`file` → `Option`).

## STUB

Трейт `Mp3Decoder` (1:1 методы libmpg.h: create/feed_header/feed_stream/
open_stream/read_stream/get_pos/set_pos/close/get_error). Реализации после
REALIZATION (см. ниже): нейтральный `TodoMp3Decoder` (имя сохранено) и
конкретный адаптер `LibMpgDecoder<B>` поверх sibling-glue `w3_b061`.
Трейт `Mp3File` (FS_Read/FS_Seek/FS_Close, pfread/pfseek) — реальный;
есть impl для `std::fs::File`.

Безопасные отклонения от C (поведение то же для корректных вызовов):
отрицательный `needBytes` → 0, `needBytes` клампится к длине буфера,
копия из out-буфера клампится к `OUTBUF_SIZE`, размер звука считается в i64
(кламп в ветку «corrupted» вместо int-переполнения). `#ifdef _DEBUG`
`MsgDev`-ветки слиты в обычные сообщения; `get_error` логируется при `ret!=0`.
`MsgDev` заменён на `&mut dyn FnMut(&str)`.

## NEEDS (для интегратора)

- Реальный кодек: подставить в `LibMpgDecoder<B>` настоящее ядро
  `w3_b061::Mpg123Core` (напр. `DriverCore` поверх непустого бэкенда
  `w3_b063` — в B063 пока только паникующий `TodoBackend` и фейки);
  `open_mpeg_stream` адаптера при этом останется `false` (см. REALIZATION).
- Подключить к движку: глобал `sound` (`sndlib_t`), `FS_Open/Read/Seek/Close`
  в `Mp3File`/`open_file`, `MsgDev(D_ERROR, ...)` в `msg`-колбэк,
  зарегистрировать в `loadformats`/`streamformat` (soundlib.h).
- Проверить `Stream_ReadMPG` на `needBytes > buffer.len()` у вызовов
  (в C это требует буфер ≥ needBytes).

## Тесты (внутри lib.rs, 9 шт.)

Fake-декодер/файл: отказ по размеру/None-буферу, create_decoder fail,
zero-size header, успешный load (контент, size, samples), stream_read через
2 фрейма + EOS→0, setpos flush/getpos, идемпотентный close, open fail,
free. Центральный `cargo test` оркестратора в PASS 1 не запускался.

## REALIZATION (cleanup W3-B048)

До: `TodoMp3Decoder` — 9× `todo!()` (все методы трейта).

После (`todo!()` в `src/` — 0, API трейта/типов сохранён):

- `TodoMp3Decoder` (имя и unit-форма сохранены) — нейтральный фолбэк без
  паник: `create_decoder -> Err(())`, header/open `false`, feed/read
  `MP3_ERR` с `*outsize=0`, pos `-1`, close no-op/идемпотентен, `get_error=""`.
- Новый конкретный адаптер `LibMpgDecoder<B: w3_b061::Mpg123Core>` поверх
  sibling `w3_b061` (libmpg-glue над драйвером `w3_b063`; зависимость
  `w3_b061 = { path = "../W3-B061" }`): create/feed_header/feed_stream/
  read_stream/getpos/setpos/close/get_error делегируют в `w3_b061::*` 1:1.
  `create_decoder` трейта безаргументный ⇒ граница `B: Default`;
  `with_backend(B)` — конструктор без `Default` (+ `is_created`/`decoder`).
  С нейтральным `w3_b061::TodoBackend` адаптер не создаётся (`mpg123_new`
  фейлится) и всё возвращает нейтрально; с реальным ядром — реальный декод
  (готового непустого `w3_b063::Mpg123Backend` в соседях нет — только
  паникующий `TodoBackend`/фейки, поэтому кодек не выдумывался).
- Единственное исключение: `open_mpeg_stream -> false`. `w3_b061` открывает
  поток C-колбэками (`*mut c_void` + `PfRead`/`PfSeek`, хранятся в хэндле),
  а здесь файл — generic `Mp3File`, который `Stream_OpenMPG` мувит в
  `MpgStream`; сырой указатель на него в декодере повиснет после мува.
  Feed-путь (`Sound_LoadMPG`) этим не затронут.

Проверка: `CARGO_TARGET_DIR=/tmp/opencode/real-w3b048 cargo test` — GREEN,
12 passed (9 прежних + `todo_decoder_is_neutral_and_never_panics`,
`libmpg_adapter_delegates_to_w3_b061_glue`,
`libmpg_adapter_neutral_backend_and_load_end_to_end` — сквозной
`Sound_LoadMPG` через `LibMpgDecoder<FakeCore>`), warnings нет.

Дополнение (независимая повторная проверка cleanup W3-B048):

- Диск на момент проверки стабилен (mtime `src/lib.rs`/`SUMMARY.md` не
  менялись), `todo!()` в `src/` — 0; код писателя не перезаписывался.
- Поправка к тексту выше: `w3_b063::TodoBackend` (= `NeutralBackend`) на
  диске НЕ паникующий — его `impl Mpg123Backend` без `todo!()`/`panic!`,
  возвращает нейтральные `MPG123_ERR`/`NEED_MORE`/`0`; декодирующего
  ридера/layer у него по-прежнему нет, поэтому реальный декод через
  `LibMpgDecoder` появится с непустым бэкендом `w3_b063` (см. NEEDS).
- Повторный прогон: `CARGO_TARGET_DIR=/tmp/opencode/real-w3b048c cargo test`
  — GREEN, 12 passed, 0 failed (те же 12 тестов, что перечислены выше).
