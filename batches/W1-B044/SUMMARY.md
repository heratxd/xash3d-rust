# W1-B044 — `xash3d/engine/common/netchan.h` → Rust (standalone crate `w1_b044`)

## Файлы
- `Cargo.toml` — package `w1_b044`, edition 2021, zero deps.
- `src/lib.rs` — порт.
- `tests/netchan.rs` — внешние тесты (size/default smoke).
- `SUMMARY.md` — этот файл.

## API

### Константы из заголовка (25)
`MAX_STREAMS=2`, `MAX_RATE=20000`, `MIN_RATE=1000`, `DEFAULT_RATE=9999.0f32`,
`NET_MAX_PAYLOAD=80000`, `HEADER_BYTES=8+MAX_STREAMS*9=26`,
`NET_MAX_MESSAGE=pad_number(NET_MAX_PAYLOAD+HEADER_BYTES,16)=80032`,
`PORT_MASTER=27010`, `PORT_CLIENT=27005`, `PORT_SERVER=27015`,
`MULTIPLAYER_BACKUP=128`, `SINGLEPLAYER_BACKUP=16`,
`MAX_FLOWS=2`, `FLOW_OUTGOING=0`, `FLOW_INCOMING=1`, `MAX_LATENT=32`,
`FRAGMENT_SIZE=1400`, `FRAG_NORMAL_STREAM=0`, `FRAG_FILE_STREAM=1`,
`NET_EXT_HUFF=1<<0`, `NET_EXT_SPLIT=1<<1`, `NET_EXT_SPLITHUFF=1<<2`,
`NETSPLIT_BACKUP=8`, `NETSPLIT_BACKUP_MASK=7`, `NETSPLIT_HEADER_SIZE=18`.
Размеры/количества — `usize`, рейты/порты/флаги потоков — `i32`, `NET_EXT_*` — `u32`.

### Структуры (8 определений, все `#[repr(C)]`, поля 1:1 в исходном порядке/типах)
- `flowstats_t { size: i32, time: f64 }` — 16 B / align 8.
- `flow_t { stats: [flowstats_t; MAX_LATENT], current: i32, nextcompute: f64, kbytespersec: f32, avgkbytespersec: f32, totalbytes: i32 }` — 544 B / 8.
- `fragbuf_s` (`fragbuf_t`) — `next: *mut fragbuf_s`, `bufferid: i32`, `frag_message: sizebuf_t`, `frag_message_buf: [u8; FRAGMENT_SIZE]`, `isfile/isbuffer: qboolean`, `filename: [i8; CS_SIZE]`, `foffset/size: i32` — 1528 B / 8 (64-bit).
- `fragbufwaiting_s` (`fragbufwaiting_t`) — `next`, `fragbufcount: i32`, `fragbufs: *mut fragbuf_t` — 24 B / 8 (64-bit).
- `netsplit_chain_packet_s` (`_t`) — `recieved_v: [u32; 8]` (опечатка оригинала сохранена), `id: u32`, `data: [u8; NET_MAX_PAYLOAD]`, `received/count: u8` — 80040 B / 4.
- `netsplit_packet_s` (`_t`) — `signature/length/part/id: u32`, `count/index: u8`, `data: [u8; NET_MAX_PAYLOAD-NETSPLIT_HEADER_SIZE]` — 80000 B / 4.
- `netsplit_s` (`_t`) — `packets: [_; NETSPLIT_BACKUP]`, `total_received{,_uncompressed}: integer64(u64)` — 640336 B / 8 (64-bit).
- `netchan_s` (`netchan_t`) — все 42 поля в порядке C: `sock: netsrc_t`, `remote_address: netadr_t`, `qport: i32`, `compress: qboolean`, тайминги `f64`, счётчики/seq `i32`, `message: sizebuf_t` + `message_buf[80000]`, `reliable_length: i32` + `reliable_buf[80000]`, массивы по `MAX_STREAMS` (`waitlist`, `reliable_fragment/fragid`, `fragbufs/fragbufcount`, `frag_startpos/frag_length: i16`, `incomingbufs`, `incomingready`, `incomingfilename: [i8; CS_SIZE]`), `flow: [flow_t; MAX_FLOWS]`, `total_sended{,_uncompressed}/total_received{,_uncompressed}: usize`, `split/splitcompress: qboolean`, `maxpacket/splitid: u32`, `netsplit: netsplit_t` — 801776 B / 8 (64-bit).

Маппинг типов: `int→i32`, `short→i16`, `uint→u32`, `size_t→usize`, `float→f32`, `double→f64`, `byte→u8`, `char[N]→[i8; N]`.
У каждой структуры — `new()` (нули/`NS_CLIENT` у канала) и ручной `Default` (derive для массивов >32 не сработал бы); большие (`fragbuf_t`, `netsplit_*`, `netchan_t`) сознательно без `Copy/Clone` — создавать на куче.

### Глобалы (7, `pub static mut`, zero-init)
`net_from: netadr_t`, `net_local: netadr_t`, `net_message: sizebuf_t`,
`net_message_buffer: [u8; NET_MAX_PAYLOAD]`, `net_speeds: *mut convar_t`,
`net_drop: i32`, `net_mempool: *mut u8`.
В C это `extern` (владелец — `net_chan.c`); здесь определения для standalone.

### Функции (24, сигнатуры из заголовка, нейтральные тела — REALIZATION)
Тел и inline-хелперов/state-machine в самом `netchan.h` нет (строки 247–274 — только объявления) —
портировать нечего, поэтому тела нейтральные (`qboolean` → `FALSE`, `int` → `0`, `void` → no-op):
`netchan_init/shutdown/setup`, `netchan_copy_normal_fragments`, `netchan_copy_file_fragments`,
`netchan_create_fragments`, `netchan_create_file_fragments`, `netchan_transmit`, `netchan_transmit_bits`,
`netchan_out_of_band`, `netchan_out_of_band_print`, `netchan_process`, `netchan_update_progress`,
`netchan_incoming_ready`, `netchan_can_packet`, `netchan_frag_send`, `netchan_clear`, `netchan_report_flow`,
`netsplit_get_long`, `huff_init`, `huff_compress_packet`, `huff_decompress_packet`,
`huff_compress_data`, `huff_decompress_data`.
Маппинг указателей: `*chan/*msg/*ns/*from` → `&mut T`; `byte*`+`length` сохранены как `*mut u8`/`*mut usize`;
`const char*` → `*const c_char`; вариадик `Netchan_OutOfBandPrint` свёрнут в `args: &[&str]` (стабильный Rust вариадиков не умеет).
Единственная реальная хелпер-функция — `pad_number(num, boundary)` (макрос `PAD_NUMBER` из включённого `net_buffer.h`, dedup), уже реализован как `const fn`.

## NEEDS
- **Dedup (локальные минимальные копии, заменить общими при интеграции):** `byte=u8`, `uint=u32`, `integer64=u64` (в `xash3d_types.h` — `unsigned long long`/`Uint64`), `CS_SIZE=64` (`common.h`), `qboolean` repr(C)-enum 4 B + `FALSE/TRUE` + `From<bool>`, `netsrc_t` (`NS_CLIENT/SERVER/COUNT`, `common.h`), `netadrtype_t`+`netadr_s/netadr_t` (`common/netadr.h`, 20 B), `sizebuf_s/sizebuf_t` (`net_buffer.h`, 32 B на 64-bit), `convar_t` — непрозрачный плейсхолдер `[u8;0]` (в заголовке только `convar_t*`; настоящее определение — `crtlib.h`).
- **24 нейтральных тела** (см. REALIZATION ниже), список в API выше. Реальные тела живут в `engine/common/net_chan.c` (фрагменты, transmit/process, netsplit) и `net_huff.c` (Huffman) — там сокеты, движковые глобалы (`net_from`/`net_message`/`net_speeds`…) и пул фрагментов; их порт — отдельный батч поверх этих сигнатур.
- **Глобалы:** при интеграции заменить `static mut`-определения на единственного владельца/маны (`extern`), чтобы не было двух копий `net_message_buffer` (80 КБ BSS).
- **`netchan_t` не класть на стек** (802 КБ): `Box`/арена фрагментов; тест `default_netchan_boxed` специально крутится в треде с 8-МБ стеком.

## REALIZATION (cleanup W1-B044)
- **Before:** 24 паникующих тела в `src/lib.rs` (секция объявлений, строки 625–776 до правки); `pad_number` уже настоящий `const fn` (строка 206).
- **Проверка заголовка:** `xash3d/engine/common/netchan.h` строки 247–274 — только объявления, inline-тел нет; `PAD_NUMBER` приходит из `net_buffer.h` и уже реализован.
- **After:** `qboolean`-функции → `FALSE` (6: `copy_normal/file_fragments`, `process`, `incoming_ready`, `can_packet`, `netsplit_get_long`), `int`-функция → `0` (`create_file_fragments`), `void`-функции → no-op (17). Итого 24, сигнатуры/API сохранены 1:1, паникующих макросов в крейтe не осталось.
- Нейтральность безопасна для вызывающих: `FALSE` = «не готово/нельзя слать/нет пакета», `0` = создан 0 фрагментов, no-op ничего не шлёт и не трогает буферы (`huff_*_data` не трогает `*length`).

## Проверка
- `cargo test` в `batches/W1-B044`: **11 passed, 0 failed** (0 unit, 0 doc-tests, варнингов нет; `CARGO_TARGET_DIR=/tmp/opencode/real-w1b044`).
- Покрыто: все 25 констант + `CS_SIZE`, `pad_number` на границах, значения/размер `qboolean`/`netsrc_t`/`netadrtype_t`, layout малых структур (все offsets), layout pointer-структур и `netchan_t` на 64-bit (size 801776, offsets всех ключевых полей), `Default`/`new()` у всех структур (у `netchan_t` — boxed на большом стеке), zero-init глобалов, тождественность typedef-алиасов, нейтральные тела всех 24 decl-only функций (`neutral_decl_only_bodies`).
