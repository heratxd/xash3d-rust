# W2-B055 — net_chan.c → Rust (PASS 1, файлы только)

Источник: `xash3d/engine/common/net_chan.c` (1840 строк) + `netchan.h`, `net_buffer.h`, `common/netadr.h`.
Crate: `batches/W2-B055/` (`w2_b055`, edition 2021, zero deps, `src/lib.rs`).

## Сделано (REAL)

- **Транспорт**: `trait Transport { send_packet(sock,to,data); recv_packet(sock) }` — все сокеты только за ней; `NetChan::receive_one` = NET_GetPacket+Process.
- **Connectionless**: `netchan_out_of_band[ _print]` (seq=-1 LE + payload, playback-gate), `is_out_of_band`.
- **Sequencing/reliable**: setup (outgoing=1), header w1/w2 (reliable<<31, frag<<30, ack reliable<<31), qport только client→server, reliable toggle `^=1`, ack-clear с C-порядком (проверка по СТАРОМУ `incoming_acknowledged`), resend-детект (`incoming_acknowledged > last_reliable && ack_bit != reliable_sequence`), stale/dup drop, `drop_count`/`last_net_drop` (бывший глобал `net_drop`), pad до 16 байт (0x01).
- **Choke**: `can_packet` (loopback не чокается, если не `choke_loopback`), `cleartime += (len+28)/rate`, rate 0 → DEFAULT_RATE.
- **Fragmentation** (2 стрима: normal/file): create_fragments[_] (chunksize bound 16..1400, bufferid с 1), create_file_fragments[_from_buffer] (bound 16..512, filename-префикс только в 1-м чанке, size/foffset), frag_send/waitlist, find_buffer_by_id, check_for_completion (ready при count==total, contiguous-флаг), copy_normal_fragments, copy_file_fragments (strip filename, `downloaded/…`, reject пустого/`..`, проверка exists инжектится), update_progress.
- **TransmitBits** целиком: stall reliable при нормальном фрагменте + выгрузка в фрагменты при >1200, сборка reliable_buf (regular++frag0++frag1, frag_startpos/frag_length в битах), unreliable только если влезает, flow-запись, split-путь через Netsplit.
- **NetSplit**: get_long (8 слотов по id&7, bool-vector дедуп, C-порядок mark→bounds→copy, lost-warning, total_received), split_into_packets + net_split_send_long через Transport.
- **Flow**: update_flow (FLOW_AVG 2/3, интервал 0.1, кольцевой буфер 32, пересчёт kbytespersec/avg) + report_flow/`pretify_mem`.
- **Типы DEDUP (минимальные)**: `SizeBuf` (LE byte-ops, LSB биты, overflow, excise_bits, seek) — зеркалит net_buffer.h только в нужном объёме; `NetAdr`/`NetSrc` — зеркалит netadr.h + NET_CompareAdr/Base/IsLocalAddress.

## Отклонения от буквального C (сознательно)

1. **Process fragment copy**: в C `BF_ReadBits(msg, buffer, bits)` читает с позиции заголовка, игнорируя `frag_offset` (temp-буфер мёртв) — при regular-префиксе это чужие байты. Порт копирует по корректному offset (wire-семантика) и excise-ит фрагмент из payload.
2. **AddBufferToList**: C-вставка никогда не ставит перед головой; порт — честная сортировка по `FRAG_GETID` (как предполагает CheckForCompletion).
3. **UpdateFlow**: баг C (bytes не сбрасывается между flow 0/1) сохранён как есть.
4. **Process qport**: C читает в неиспользуемую локалку и сравнивает полный адрес — так же здесь (`last_seen_qport` только диагностика). Base-adr+qport матч из комментария не реализован (в C тоже нет).
5. **File fragments не из FS**: `create_file_fragments(filename, bytes)` — байты даёт вызывающий; transmit-time чтение с диска заменено предзагрузкой (isbuffer=false, size/foffset/filename сохранены, проверка размера на transmit идёт по `size` как в C). CopyFileFragments возвращает данные вместо FS_WriteFile.
6. **Нет cvar/глобалов**: blocksize/chokeloop/playback — поля канала; `net_drawslider`-гейт и `reconnect` при lost fragment — ответственность вызывающего (счётчики `lost_fragment_warnings` есть).
7. Port в NetAdr host-order (C — network-order).

## NEEDS (стубы)

- **Huffman** (`compress`-флаг сохранён, no-op): Huff_CompressPacket/DecompressPacket, Huff_CompressData/DecompressData (NetSplit). Totals считаются как uncompressed==wire.
- **FS**: чтение файлов для non-buffer фрагментов, FS_WriteFile в CopyFileFragments, FS_FileSize/FileExists — нужен trait/колбэк при интеграции.
- **DEDUP**: SizeBuf и NetAdr слить с каноническими net_buffer/netadr портами; `pretify_mem` — с mathlib/common одним.
- **Интеграция**: `CL_WarnLostSplitPacket`, MsgDev-логи, `scr_download` cvar, reconnect при lost fragment, `Cbuf_AddText`.
- NetSplit count/index — u8 (wrap при >256 частей, как в C).
- `transmit_bits` при `reliable_length>0` и resend переиспользует старые frag-заголовки — сохранено как в C (фронт-очередь уже `pop_front`).

## Тесты (в lib.rs, `#[cfg(test)]`)

19 тестов: fragid make/get, setup defaults, out-of-band -1/playback, unreliable roundtrip+ack, reliable ack clear+toggle, resend после dropped reliable, duplicate/stale/wrong-address/too-short, drop counting, normal fragments roundtrip (interleaved pump 16-байт чанки), file fragments roundtrip + `..` reject, choke can_packet/cleartime (loopback vs remote), reliable+unreliable в одном пакете, netsplit roundtrip out-of-order+dup+transport, split-канал при oversize, SizeBuf bit semantics/excise/overflow, flow accounting, progress+receive_one через trait, NetAdr compare, empty-packet padding.

Центральный `cargo test` не запускался (PASS 1: файлы только).

## FIX PASS (2026-12-12): 18 passed / 1 failed → 19 passed / 0 failed

Суд по C (`xash3d/engine/common/net_buffer.c:611-627`, `BF_ExciseBits`): реализация не виновата, чинил тест. C удаляет `[startbit, startbit+bitstoremove)` и сдвигает хвост влево (`nDataBits -= bitstoremove`) — Rust `excise_bits_vec` повторяет это верно. Падал `sizebuf_bit_semantics`: на `AABBCC` с `excise_bits(8, 16)` тест ждал `ACC`, но удаляются только байты 1..2 (второй `A`, первый `B`), остаток — `ABCC` (48-16=32 бита). Фикс: только ожидание в тесте (`b"ABCC"` + `num_bits_written()==32`), прод-код не тронут. `cargo test` в `batches/W2-B055/`: 19 passed / 0 failed (+0 doc-tests).
