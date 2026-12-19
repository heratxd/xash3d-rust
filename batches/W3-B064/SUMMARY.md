# W3-B064 — libmpg/parse.c (1083 строки)

Порт `xash3d/engine/common/soundlib/libmpg/parse.c` → крейт `w3_b064`,
edition 2021, zero deps, один `src/lib.rs` (2296 строк с тестами/доком).
Локально прогнан `cargo test` (артефакты в `/tmp`, в батч не попали):
16/16 тестов зелёные. Центральный прогон оркестратора — по PASS 1.

## REALIZATION (повторный пасс по W3-B064)

- `do_layer3` привязан к настоящему декодеру W3-B060: в `Cargo.toml`
  добавлен path-dep `w3_b060 = { path = "../../batches/W3-B060" }`.
  Прямой fn-указатель не встаёт (у B060 свой тип handle и сигнатура
  `(&mut B060Handle, &Layer3Tables)`), поэтому `Mpg123Handle` получил
  аддитивное поле `layer3_state: Option<Box<w3_b060::Mpg123Handle>>`:
  лениво создаётся при первом вызове (`down_sample_sblimit=32` +
  `init_layer3_stuff`), дальше на каждый кадр синхронизация скаляров
  и битридера B064 ↔ B060 и снимки буферов `bsbuf`/`bsbufold`
  (смещения wordpointer у обоих крейтов от начала bsbuf), вызов
  `w3_b060::do_layer3_global`, обратная синхронизация
  (включая хвост bsbuf от `set_pointer`). Состояние B060
  персистентно между кадрами (hybrid_block/gainpow2/limits).
  Synth адаптер не ставит (контракт B060 — явный
  `install_synth_b067` интегратором на состоянии; PCM тогда копится
  в `synth_handle` B067 внутри `layer3_state` и дренится оттуда).
  IMDCT внутри актуального B060 настоящий (делегирует `w3_b052`).
  NB: B060 был реализован соседним пассом параллельно с этим —
  адаптер перепроверен против B060 как есть на диске сейчас
  (его `lib.rs` менялся во время пасса).
- `do_layer1`/`do_layer2`: отдельных крейтов Layer I/II в дереве нет
  (grep по `batches/`: только чужие стабы без тел в W3-B056) —
  нейтральные тела `MPG123_ERR` с документированной причиной,
  без паники; `decode_header` для lay 1/2 по-прежнему `PARSE_BAD`
  как C-switch компактной сборки. В `src/lib.rs` паникующих
  заглушек не осталось.
- Reader не трогался: `MemoryReader`/`ParseReader` уже реальные.
- API сохранён (единственное аддитивное изменение — поле
  `layer3_state` в `Mpg123Handle` + dep на `w3_b060`).
  Тесты: было 16/16, стало 18/18 (`do_layer3_adapter_silent_frame` —
  вызов по назначенному fn-указателю + персистентность состояния;
  `do_layer1_layer2_neutral_err`). Прогон:
  `CARGO_TARGET_DIR=/tmp/opencode/real-w3b064 cargo test` — GREEN,
  warning'и только от зависимостей (w3_b060/w3_b052/w3_b067).

## Сделано (реальная логика, как в C)

- **Таблицы и базовая математика**: `TABSEL_123` (+ `TABSEL_MPEG1/2`,
  индекс 15 — явный неявный C-нуль), `FREQS[9]`.
- **Layer I/II/III parse-математика из файла**: `compute_bpf` (L1:
  `br*12000*4/(freq<<lsf)`; L2/L3: `br*144000/(freq<<lsf)`; default 1.0),
  `frame_bitrate`, `frame_freq`, `mpg123_tpf` (bs={0,384,1152,1152}),
  `mpg123_spf`, `get_songlen` (включая ветку `no<0` по filelen/bpf),
  хелперы `samples_per_frame` (384/1152/576|1152) и `layer23_framesize`
  (целочисленная формула C: `br*144000/(freq<<lsf)+padding-4`).
  **Allocation/subband-математики (alloc_1/alloc_2, subband-циклы) в
  parse.c нет** — в дереве нет layer1.c/layer2.c, а `decode_header`
  компактной сборки содержит только case 3 и отвергает lay 1/2
  (`PARSE_BAD`, поля при этом уже выставлены — воспроизведено).
- **Заголовки**: `decode_header` целиком (lay/lsf/mpeg25 по версии,
  все поля битов, freeformat с `guess_freeformat_framesize` и лимитом
  5 попыток, ssize/spf по каналам/LSF/CRC, framesize Layer III,
  гард `> MAXFRAMESIZE`), `head_check`, `head_compatible`,
  `header_mono`, `bit_read_long/short`, `synchsafe_to_long` (макрос C).
- **Xing/LAME** (`check_lame_tag`): смещения 32/17/9 по stereo×lsf,
  гард нулей перед тегом, флаги frames/bytes/TOC/quality с
  `check_bytes_left` на каждый блок, `track_frames` +
  `MPG123_GAPLESS`-init, filelen из Xing bytes, TOC 100 байт,
  LAME-extra: версия→gain_offset 6 для <3.95 (ручной разбор
  `sscanf "%u.%u"`), vbr-метод 1/8→CBR 2/9→ABR иначе VBR,
  ReplayGain 2×(9 бит, знак, origin), ABR rate, delay/padding 12 бит,
  хвост `check_lame_tag_yes` с переключением буфера.
- **Чтение фрейма** (`read_frame` целиком, goto→блоки
  `bad`/`read_again`/`init_resync`): `halfspeed_do` на входе (повтор
  кадра, CRC-skip через реальный `getbits`), forget-вызовы,
  `skip_junk` (ID3v2, RIFF→`data`, мусор с resync_limit),
  повторный `decode_header` после skip_junk (как в C), `wetwork`
  (ID3v1 `TAG` 124 байта + metaflags/READER_ID3TAG, ID3v2, ресинк-цикл
  с `bitreservoir=0`), `do_readahead` (skip framesize→head→back),
  чтение тела в `bsspace[bsnum]+512` с флипом буферов, LAME-дискард
  первого кадра через `read_again`, `do_rva` на старте потока,
  mean_framesize, FRANKENSTEIN по track/gapless_frames, индекс
  `FI_NEXT`+`fi_add`, header_change-логика целиком, хвост
  `read_frame_bad` (restore framesize/halfphase, err→ERR_READER).
- **ID3**: `parse_new_id3` (synchsafe, footer-флаг) с сохранённой
  C-особенностью: footer скипается длиной тега повторно, а не 10 байтами;
  `handle_id3v2`, `forget_head_shift` (forget каждые 1024 байта,
  последние 4 байта остаются), `halfspeed_prepare/do` (ssave 34 байта).
- **Локальные dedup-expanded порты соседних файлов** (реальные, при
  интеграции слить с владельцами): `getbits` (getbits.h),
  `frame_gapless_init`/`frame_fill_toc`/`get_rva`/`do_rva` (frame.c),
  `FrameIndex` + `fi_add/shrink/resize` (index.c), HDR-маски/извлечения
  (mpeghead.h, W3-B062), `Mpg123Parm`/`Rva` (frame.h/mpg123.h).
- **Ридер**: трейт [`ParseReader`] с сигнатурами методов B065 `Reader`
  (`head_read/head_shift/skip_bytes/read_frame_body/back_bytes/tell/
  fullread/forget` + доступ к `rdat.flags/filelen`) и реальный
  in-memory [`MemoryReader`] (seekable, BE-заголовки, forget-счётчик) —
  на нём гоняются сквозные тесты `read_frame`.

Реплика состояния `Mpg123Handle` — dedup-expanded, только используемые
parse.c поля в C-порядке; указатели развёрнуты: `bsbuf/bsbufold` →
`(slot, off)` в `bsspace[2]` (init как frame.c: bsbuf=bsspace[1]+0,
bsnum=0), `wordpointer` → смещение, `xing_toc` → `Option<Box<[u8;100]>>`,
`rd` → `Option<Box<dyn ParseReader>>`, `do_layer: Option<LayerFn>`.

## Stub / за трейтом (хуки, перечислены для интегратора) — обновлено в REALIZATION

- `do_layer3` — настоящий адаптер к W3-B060 (см. REALIZATION выше);
  назначается в `decode_header` как fn-указатель, parse.c его не вызывает.
  Synth-вывод адаптер не ставит (явный `install_synth_b067` интегратором).
- `do_layer1` / `do_layer2` — нейтральный `MPG123_ERR` (крейтов Layer I/II
  в дереве нет; в parse.c не назначаются, `decode_header` для lay 1/2 →
  `PARSE_BAD`). Паникующих заглушек в крейтe не осталось.
- `ParseReader` — настоящий ридер: reader.c (W3-B065, `Reader`); сюда
  нужен адаптер `Reader: ParseReader` (сигнатуры методов уже совпадают,
  rdat — поле `Reader.rdat`).
- `make_decode_tables` — опциональный хук-поле `Option<fn>` (tabinit.c,
  W3-B068); `None` = C NULL, проверка в `do_rva` сохранена.
- DCT36/DCT64/synth напрямую parse.c не трогает — только через do_layer*.

## Отклонения от C (осознанные, задокументированы в коде)

- `frame_bitrate`/`frame_freq`/`mpg123_tpf` при индексе вне таблицы
  возвращают 0/`MPG123_ERR` вместо C-UB (lay=0 → индекс −1).
- Тело фрейма в `read_frame` читается во временный Vec и копируется
  в слот (в C напрямую в `newbuf`); `check_lame_tag` читает снимок
  тела в локальный Vec (в C по указателю). Поведение то же.
- `wetwork`→ID3v2: `*newheadp` остаётся обнулённым, как в C
  (handle_id3v2 результат возвращается напрямую).

## NEEDS (следующий пасс / интегратор)

- Связка с W3-B060: СДЕЛАНО в REALIZATION (адаптер через `layer3_state`;
  synth — явным `install_synth_b067` интегратором + дренирование буфера
  B067 из состояния). Судьба `do_layer1/do_layer2`: пока нейтральный
  `MPG123_ERR` — при появлении Layer I/II-декодеров привязать адаптерами
  по образцу `do_layer3` и расширить `decode_header` case 1/2
  (spf 384/1152, ssize, framesize — формулы bpf в `compute_bpf` уже есть).
- Адаптер B065 `Reader` → `ParseReader` (rdat flags/filelen из `Reader.rdat`),
  слияние `MemoryReader` с настоящим ридером (оставить только за трейтом).
- Слияние типов dedup: `Mpg123Handle`/`Mpg123Parm`/`Rva`/`FrameIndex`
  с mpg123.h/frame.h/index.h батчами; коды ошибок/флаги `MPG123_*`;
  HDR_* константы с W3-B062; `getbits` с набором getbits.h; `do_rva/
  frame_gapless_init/frame_fill_toc` с W3 frame.c; `fi_*` с index.c.
- `frame_gapless_realinit` (frame.c) — вне parse.c, не портирован;
  `begin_os/end_os/fullend_os` ставит он, здесь только заглушка-поля.
- `set_pointer` дублирует W3-B060 (dedup при слиянии — одна реализация).

## Счётчики

- Файлов: 3 (Cargo.toml, src/lib.rs, SUMMARY.md).
- Публичных функций/методов: 50; публичных типов: 13
  (5 алиасов + 2 fn-типа + трейт + 5 struct).
- Тестов в `#[cfg(test)]`: 18 (16 базовых PASS 1 + REALIZATION:
  `do_layer3_adapter_silent_frame`, `do_layer1_layer2_neutral_err`;
  head_check/compatible, decode_header M1L3/M2L3+CRC/L2-BAD, bpf по слоям,
  synchsafe/bit_reads, read_frame 2 кадра / LAME-дискард / ID3v2-скип,
  parse_new_id3 footer-квirk, wetwork TAG, halfspeed, set_pointer+getbits,
  songlen/spf NULL-ветки, gapless/toc, frame index shrink).
- `src/lib.rs`: 2296 строк (PASS 1) → 2432 (REALIZATION, адаптер+тесты).
