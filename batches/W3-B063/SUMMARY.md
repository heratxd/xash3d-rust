# W3-B063 — libmpg/mpg123.{c,h} (970 + 495 строк)

Порт ядра-драйвера libmpg123 в `src/lib.rs` (edition 2021; deps — только
path-deps на сиблинги W3-B052/W3-B053/W3-B055/W3-B068, см. REALIZATION).

## Done (реальная логика именно mpg123.c/h)

- **Константы/enums mpg123.h**: все 48 кодов ошибок (`MPG123_DONE..INT_OVERFLOW`),
  18 параметров (`MPG123_VERBOSE..FEEDBUFFER`), 13 флаг-бинов, RVA (OFF/MIX/ALBUM/MAX),
  `FRAME_*`, VBR, `MPG_MD_*`, `SINGLE_*`, `MPG123_ID3/NEW_ID3`, `SBLIMIT/SSLIMIT/
  INDEX_SIZE/GAPLESS_DELAY/SHORT_SCALE`, `M_PI/M_SQRT2`, typedef'ы
  (`Byte/Word/Ulong/Uint/MpgOffT/MpgSsizeT`), тождественные real-макросы
  (15 функций `double_to_real*`/`real_mul*`/`real_scale*`),
  кодировки fmt123.h и флаги reader.h (expanded-for-file), `mpg123_id3v1`.
- **Структуры**: `Mpg123Handle` — поле-в-поле `mpg123_handle_s` (mpg123.h:246-418),
  все вложенные типы развёрнуты локально: `Mpg123Parm` (frame.h, дефолт =
  `frame_default_parm` из frame.c), `AudioFormat`, `OutBuffer`, `FrameIndex`
  (+`fi_next`), `ReaderData`/`BufferChain`/`Buffy` (reader.h, fn-типы как
  `Option<unsafe extern "C" fn(..)>`), `SynthTables` (synth.h), `AlTable`,
  `RvaData`, `Layer3Scratch`. Отклонения (указатели C): `OutBuffer.p`,
  `wordpointer`, `bsbuf/bsbufold` — смещения `usize`; `do_layer_id`/`rd`/
  synth-слоты/`make_decode_tables` — токены `i32`, диспетчеризация через бэкенд;
  буферы `byte*` — `Vec<u8>`; `alloc` — `Option<AlTable>` по значению.
  Макросы `SEEKFRAME`/`track_need_init` — функции `seekframe`/`track_need_init`.
- **Жизненный цикл**: `mpg123_init` (AtomicBool, идемпотентна; init_layer3 +
  prepare_decode_tables через бэкенд, проверка размеров типов), `mpg123_exit`
  (пустая, как в C), `mpg123_new`, `mpg123_parnew` (+приватный `parnew_inner`
  с явным флагом initialized для детерминированных тестов),
  `mpg123_par` (все case 1:1, включая отсутствие START_FRAME/DECODE_FRAMES —
  падают в BAD_PARAM), `mpg123_param` (INDEX_SIZE->`frame_index_setup` с
  `err=INDEX_FAIL`, FEEDPOOL/FEEDBUFFER->`bc_poolsize`), `mpg123_close`,
  `mpg123_delete`, `mpg123_open_handle` (без `r_read_handle` -> BAD_CUSTOM_IO),
  `mpg123_open_feed`, `mpg123_replace_reader_handle`.
- **Декодовый драйвер (вся логика файла REAL)**: `decode_update`
  (down_sample 0/1/2/3, sblimit, outblock, single по FORCE_MONO/channels,
  synth+outbuffer+RVA), `get_next_frame` (игнор-кадры через do_layer, NEED_MORE,
  DONE по концу файла, header_change, doublespeed, fresh/gapless-ветка с
  рекурсией), `init_track`, `sample_adjust`/`sample_unadjust` (gapless-плейсхолдер
  в хвосте), `frame_buffercheck` (lastoff/firstoff обрезы, own_buffer vs memmove),
  `decode_the_frame` (zero-fill до `decoder_synth_bytes`), `mpg123_decode`
  (NEW_FORMAT/NO_SPACE/копирование кусками/`done`), `mpg123_read`,
  `mpg123_feed` (NULL-вход -> NULL_BUFFER, сброс ERR_READER),
  `mpg123_getformat`, `mpg123_scan`, `mpg123_tell`, `mpg123_seek`+`do_the_seek`
  (ранние выходы по num/fnum, real seek через `reader_seek_frame`), 
  `mpg123_safe_buffer`, `mpg123_outblock`,
  таблица из 44 строк ошибок + `mpg123_plain_strerror` + `get_error`.
- NULL-хэндл в C везде исчезает (ссылки/`Option`); `mpg123_tell` для живого
  хэндла >= 0 — ветка `pos<0 && whence!=SEEK_SET` в seek сохранена, но
  недостижима (0-vs-err NULL в C).

## REALIZATION (W3-B063, повторный проход)

Before: `grep -c 'todo!()'` = 4 текстовых места (1 макрос `todo_backend!` в
`TodoBackend` ×34 метода + 3 `todo!()`-дефолта DCT в трейте = 37
паникующих методов; `todo_backend_stub` should_panic тест). 20 тестов PASS.

After: `todo!()` в коде — 0 (и в доках). Трейт `Mpg123Backend` получил
нейтральные дефолты у всех методов (no-op / `MPG123_OK` / честный
`MPG123_ERR` для ридера и синта / `MPG123_NEED_MORE` у `read_frame` —
без паник); `TodoBackend` (имя и синоним `NeutralBackend` сохранены)
переопределяет поверх дефолтов:

- **Делегирование соседним крейтам** (path-deps в Cargo.toml):
  - `w3_b052` (dct36.c): `dct36`/`dct12` — чистые функции над срезами,
    API совместимо; вход/сырьё копируются в scratch (`dct36` в B052
    мутирует `inbuf`, сигнатура B063 — `&[f32]`; `dct12` rawout1: B052
    `&[f32]` vs B063 `&mut [f32]`). Короткие срезы — no-op вместо паник
    индексов B052.
  - `w3_b053` (dct64.c): `dct64` 1:1, с гардами по precondition B053.
  - `w3_b055` (format.c): `frame_output_format`, `decoder_synth_bytes`,
    `samples_to_bytes`, `bytes_to_samples` (гард деления на 0),
    `outblock_bytes`, `postprocess_buffer`, `invalidate_format`,
    `frame_freq` (гард индекса 0..9 вместо паники B055) и `mpg123_fmt_all`
    при `frame_init_par(None)`. У B055 минимальный хэндл
    (`stereo/sampling_frequency/p/af/buffer{data,fill}/err`) — маппинг
    туда-обратно локальными `fmt_handle`/`fmt_back`/`fmt_parm`.
  - `w3_b068` (tabinit.c): `make_decode_tables` при `set_synth_functions`/
    `do_rva` через `DecodeWindowState` (`decwin`+`lastscale`+`p.outscale`).
- **frame.c/index.c локально на полях этого хэндла** (тела сверены с C
  в `xash3d/engine/common/soundlib/libmpg/frame.c`): `frame_init_par`
  (fixed_reset, сброс reader-fn, bc_prepare-поля, fi_init+index_setup),
  `frame_index_setup`+`fi_resize` (по B059: shrink при уменьшении,
  try_reserve), `frame_reset`/`frame_exit`/`frame_outbuffer`/
  `frame_buffers_reset`, `frame_gapless_realinit/update`,
  `frame_set_frameseek/seek` (ignoreframe, offset/outs — включая
  дословную C-семантику «только down_sample==0, иначе 0»),
  `do_rva`, `init_synth` (токены таблиц = 1to1-с16), `set_synth_functions`
  (по B067: ENC_16-гейт, токены plain/stereo/mono, alloc буферов, окно B068).
  `bc_poolsize` — тело B065 (два поля пула) в дефолте трейта.

Оставшиеся truly-external (свои несовместимые handle-типы у сиблингов —
прямой адаптер без переделки их API невозможен; покрыты нейтральными
дефолтами трейта, не паниками):

- `read_frame` (B064 parse: свой `Mpg123Handle`+`ParseReader`, layer-функции
  там — заглушки), `do_layer*` (B060 layer3: свой handle+таблицы, DCT внутри
  — стабы; B061 layer1/2 аналогично) — дефолты `NEED_MORE` / 0.
- Ридер (`open_stream_handle`, `open_feed`, `feed_more`, `reader_seek_frame`,
  `reader_close`) — B065 владеет `Reader`/файлами, в B063 только токен `rd` —
  дефолты `MPG123_ERR` (open/feed/seek) / no-op (close).
- `init_layer3` (B060: значение `Layer3Tables` без хранилища в хэндле) и
  `prepare_decode_tables` (B068: значение `CosTables`) — no-op;
  `frame_skip` — no-op (set_pointer B064 не сведён с offset-моделью
  `bsbuf`/`wordpointer` B063).

API этого файла сохранён (сигнатуры трейта и функций не менялись; у
методов трейта появились дефолты — существующие имплементации, включая
тестовый `Fake`, компилируются без изменений).

Финальный проход по гардам (без паник поверх делегирований): дефолт
`frame_output_format` проверяет прекондиции B055 (эффективные каналы
1..=2 с учётом FORCE_MONO/STEREO, `sampling_frequency` 0..9,
`down_sample` 0..=30) и возвращает честный `MPG123_ERR` +
`err=MPG123_BAD_OUTFORMAT`; дефолт `postprocess_buffer` клампит `fill`
длиной `data` перед B055; гард `TodoBackend::dct36` требует
`wintab.len() >= 36` (B052 индексирует до 35); `index_resize_local`
не паникует при `data.len() < fill`.

## Проверка

`cargo test` (`CARGO_TARGET_DIR=/tmp/opencode/real-w3b063b`): **22 passed, 0 failed**
(было 20; panic-тест `todo_backend_stub` заменён тремя новыми:
нейтральность всех внешних вызовов без паник (включая гарды
frame_output_format/postprocess/dct36) + `mpg123_decode`→NEED_MORE,
тождественность DCT прямому вызову B052/B053 и формат-делегирование
B055 `-- fresh_handle`-значения, frame-lifecycle
init_par/synth/outbuffer/gapless/seek/reset/exit/parnew). Frozen
`Fake`-тесты драйвера (19) не тронуты и проходят как раньше. `Cargo.lock`
после прогона удалён (воссоздастся при сборке).
