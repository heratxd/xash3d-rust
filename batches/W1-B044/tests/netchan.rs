use std::mem::{offset_of, size_of, align_of};
use w1_b044::*;

#[test]
fn constants_exact() {
    assert_eq!(MAX_STREAMS, 2);
    assert_eq!(MAX_RATE, 20000);
    assert_eq!(MIN_RATE, 1000);
    assert_eq!(DEFAULT_RATE, 9999.0f32);
    assert_eq!(NET_MAX_PAYLOAD, 80000);
    assert_eq!(HEADER_BYTES, 26);
    assert_eq!(NET_MAX_MESSAGE, 80032);
    assert_eq!(PORT_MASTER, 27010);
    assert_eq!(PORT_CLIENT, 27005);
    assert_eq!(PORT_SERVER, 27015);
    assert_eq!(MULTIPLAYER_BACKUP, 128);
    assert_eq!(SINGLEPLAYER_BACKUP, 16);
    assert_eq!(MAX_FLOWS, 2);
    assert_eq!(FLOW_OUTGOING, 0);
    assert_eq!(FLOW_INCOMING, 1);
    assert_eq!(MAX_LATENT, 32);
    assert_eq!(FRAGMENT_SIZE, 1400);
    assert_eq!(FRAG_NORMAL_STREAM, 0);
    assert_eq!(FRAG_FILE_STREAM, 1);
    assert_eq!(NET_EXT_HUFF, 1);
    assert_eq!(NET_EXT_SPLIT, 2);
    assert_eq!(NET_EXT_SPLITHUFF, 4);
    assert_eq!(NETSPLIT_BACKUP, 8);
    assert_eq!(NETSPLIT_BACKUP_MASK, 7);
    assert_eq!(NETSPLIT_HEADER_SIZE, 18);
    assert_eq!(CS_SIZE, 64);
}

#[test]
fn pad_number_matches_c_macro() {
    // PAD_NUMBER(0,4)=0, (1,4)=4, (5,8)=8
    assert_eq!(pad_number(0, 4), 0);
    assert_eq!(pad_number(1, 4), 4);
    assert_eq!(pad_number(4, 4), 4);
    assert_eq!(pad_number(5, 8), 8);
    assert_eq!(pad_number(NET_MAX_PAYLOAD + HEADER_BYTES, 16), NET_MAX_MESSAGE);
    assert_eq!(NET_MAX_PAYLOAD + HEADER_BYTES, 80026);
}

#[test]
fn qboolean_and_enums() {
    assert_eq!(size_of::<qboolean>(), 4);
    assert_eq!(qboolean::False as i32, 0);
    assert_eq!(qboolean::True as i32, 1);
    assert_eq!(qboolean::default(), FALSE);
    assert_eq!(qboolean::from(true), TRUE);
    assert_eq!(bool::from(FALSE), false);
    assert_eq!(netsrc_t::NS_CLIENT as i32, 0);
    assert_eq!(netsrc_t::NS_SERVER as i32, 1);
    assert_eq!(netsrc_t::NS_COUNT as i32, 2);
    assert_eq!(netsrc_t::default(), netsrc_t::NS_CLIENT);
    assert_eq!(netadrtype_t::NA_UNUSED as i32, 0);
    assert_eq!(netadrtype_t::NA_BROADCAST_IPX as i32, 5);
    assert_eq!(size_of::<netsrc_t>(), 4);
    assert_eq!(size_of::<netadrtype_t>(), 4);
}

#[test]
fn small_struct_layout() {
    // flowstats_t: {i32; f64} -> 16/8 (64-bit), offsets 0/8
    assert_eq!(size_of::<flowstats_t>(), 16);
    assert_eq!(align_of::<flowstats_t>(), 8);
    assert_eq!(offset_of!(flowstats_t, size), 0);
    assert_eq!(offset_of!(flowstats_t, time), 8);

    // flow_t: 32*16=512 stats, current@512, nextcompute@520 (pad 4),
    // kbytes@528, avg@532, totalbytes@536 -> 544/8
    assert_eq!(size_of::<flow_t>(), 544);
    assert_eq!(align_of::<flow_t>(), 8);
    assert_eq!(offset_of!(flow_t, stats), 0);
    assert_eq!(offset_of!(flow_t, current), 512);
    assert_eq!(offset_of!(flow_t, nextcompute), 520);
    assert_eq!(offset_of!(flow_t, kbytespersec), 528);
    assert_eq!(offset_of!(flow_t, avgkbytespersec), 532);
    assert_eq!(offset_of!(flow_t, totalbytes), 536);

    // netadr_t: enum@0, ip@4, ipx@8, port@18 -> 20/4 (target-independent-ish:
    // enum is 4 bytes in repr(C), no pointer fields)
    assert_eq!(size_of::<netadr_t>(), 20);
    assert_eq!(align_of::<netadr_t>(), 4);
    assert_eq!(offset_of!(netadr_t, r#type), 0);
    assert_eq!(offset_of!(netadr_t, ip), 4);
    assert_eq!(offset_of!(netadr_t, ipx), 8);
    assert_eq!(offset_of!(netadr_t, port), 18);

    // netsplit_packet_t: 4*u32=16, count@16, index@17, data@18 -> 80000/4
    assert_eq!(size_of::<netsplit_packet_t>(), 80000);
    assert_eq!(align_of::<netsplit_packet_t>(), 4);
    assert_eq!(offset_of!(netsplit_packet_t, signature), 0);
    assert_eq!(offset_of!(netsplit_packet_t, count), 16);
    assert_eq!(offset_of!(netsplit_packet_t, index), 17);
    assert_eq!(offset_of!(netsplit_packet_t, data), 18);

    // netsplit_chain_packet_t: recieved_v@0..32, id@32, data@36,
    // received@80036, count@80037 -> padded to 80040/4
    assert_eq!(size_of::<netsplit_chain_packet_t>(), 80040);
    assert_eq!(align_of::<netsplit_chain_packet_t>(), 4);
    assert_eq!(offset_of!(netsplit_chain_packet_t, recieved_v), 0);
    assert_eq!(offset_of!(netsplit_chain_packet_t, id), 32);
    assert_eq!(offset_of!(netsplit_chain_packet_t, data), 36);
    assert_eq!(offset_of!(netsplit_chain_packet_t, received), 80036);
    assert_eq!(offset_of!(netsplit_chain_packet_t, count), 80037);
}

#[cfg(target_pointer_width = "64")]
#[test]
fn pointer_struct_layout_64() {
    // sizebuf_t: qboolean@0, pad, pDebugName@8, pData@16, iCurBit@24, nDataBits@28
    assert_eq!(size_of::<sizebuf_t>(), 32);
    assert_eq!(align_of::<sizebuf_t>(), 8);
    assert_eq!(offset_of!(sizebuf_t, bOverflow), 0);
    assert_eq!(offset_of!(sizebuf_t, pDebugName), 8);
    assert_eq!(offset_of!(sizebuf_t, pData), 16);
    assert_eq!(offset_of!(sizebuf_t, iCurBit), 24);
    assert_eq!(offset_of!(sizebuf_t, nDataBits), 28);

    // fragbufwaiting_t: next@0, fragbufcount@8, fragbufs@16 -> 24/8
    assert_eq!(size_of::<fragbufwaiting_t>(), 24);
    assert_eq!(offset_of!(fragbufwaiting_t, next), 0);
    assert_eq!(offset_of!(fragbufwaiting_t, fragbufcount), 8);
    assert_eq!(offset_of!(fragbufwaiting_t, fragbufs), 16);

    // fragbuf_t: next@0, bufferid@8, frag_message@16 (32), buf@48 (1400),
    // isfile@1448, isbuffer@1452, filename@1456 (64), foffset@1520, size@1524
    assert_eq!(size_of::<fragbuf_t>(), 1528);
    assert_eq!(align_of::<fragbuf_t>(), 8);
    assert_eq!(offset_of!(fragbuf_t, next), 0);
    assert_eq!(offset_of!(fragbuf_t, bufferid), 8);
    assert_eq!(offset_of!(fragbuf_t, frag_message), 16);
    assert_eq!(offset_of!(fragbuf_t, frag_message_buf), 48);
    assert_eq!(offset_of!(fragbuf_t, isfile), 1448);
    assert_eq!(offset_of!(fragbuf_t, isbuffer), 1452);
    assert_eq!(offset_of!(fragbuf_t, filename), 1456);
    assert_eq!(offset_of!(fragbuf_t, foffset), 1520);
    assert_eq!(offset_of!(fragbuf_t, size), 1524);

    // netsplit_t: 8*80040=640320, totals @640320/@640328 -> 640336/8
    assert_eq!(size_of::<netsplit_t>(), 640336);
    assert_eq!(align_of::<netsplit_t>(), 8);
    assert_eq!(offset_of!(netsplit_t, packets), 0);
    assert_eq!(offset_of!(netsplit_t, total_received), 640320);
    assert_eq!(offset_of!(netsplit_t, total_received_uncompressed), 640328);

    // netchan_t offsets (64-bit derivation in SUMMARY.md)
    assert_eq!(offset_of!(netchan_t, sock), 0);
    assert_eq!(offset_of!(netchan_t, remote_address), 4);
    assert_eq!(offset_of!(netchan_t, qport), 24);
    assert_eq!(offset_of!(netchan_t, compress), 28);
    assert_eq!(offset_of!(netchan_t, last_received), 32);
    assert_eq!(offset_of!(netchan_t, incoming_sequence), 80);
    assert_eq!(offset_of!(netchan_t, last_reliable_sequence), 104);
    assert_eq!(offset_of!(netchan_t, message), 112);
    assert_eq!(offset_of!(netchan_t, message_buf), 144);
    assert_eq!(offset_of!(netchan_t, reliable_length), 80144);
    assert_eq!(offset_of!(netchan_t, reliable_buf), 80148);
    assert_eq!(offset_of!(netchan_t, waitlist), 160152);
    assert_eq!(offset_of!(netchan_t, fragbufs), 160184);
    assert_eq!(offset_of!(netchan_t, incomingbufs), 160216);
    assert_eq!(offset_of!(netchan_t, incomingfilename), 160240);
    assert_eq!(offset_of!(netchan_t, flow), 160304);
    assert_eq!(offset_of!(netchan_t, total_sended), 161392);
    assert_eq!(offset_of!(netchan_t, split), 161424);
    assert_eq!(offset_of!(netchan_t, maxpacket), 161432);
    assert_eq!(offset_of!(netchan_t, netsplit), 161440);
    assert_eq!(size_of::<netchan_t>(), 801776);
    assert_eq!(align_of::<netchan_t>(), 8);
}

#[test]
fn defaults_small_structs() {
    let fs = flowstats_t::default();
    assert_eq!(fs.size, 0);
    assert_eq!(fs.time, 0.0);

    let f = flow_t::new();
    assert_eq!(f.current, 0);
    assert_eq!(f.nextcompute, 0.0);
    assert_eq!(f.kbytespersec, 0.0);
    assert_eq!(f.avgkbytespersec, 0.0);
    assert_eq!(f.totalbytes, 0);
    assert_eq!(f.stats[31].size, 0);
    assert_eq!(f.stats[31].time, 0.0);

    let adr = netadr_t::new();
    assert_eq!(adr.r#type, netadrtype_t::NA_UNUSED);
    assert_eq!(adr.ip, [0; 4]);
    assert_eq!(adr.ipx, [0; 10]);
    assert_eq!(adr.port, 0);

    let sb = sizebuf_t::new();
    assert_eq!(sb.bOverflow, FALSE);
    assert!(sb.pDebugName.is_null());
    assert!(sb.pData.is_null());
    assert_eq!(sb.iCurBit, 0);
    assert_eq!(sb.nDataBits, 0);

    let fw = fragbufwaiting_t::new();
    assert!(fw.next.is_null());
    assert_eq!(fw.fragbufcount, 0);
    assert!(fw.fragbufs.is_null());

    let fb = fragbuf_t::new();
    assert!(fb.next.is_null());
    assert_eq!(fb.bufferid, 0);
    assert_eq!(fb.isfile, FALSE);
    assert_eq!(fb.isbuffer, FALSE);
    assert_eq!(fb.foffset, 0);
    assert_eq!(fb.size, 0);
    assert_eq!(fb.frag_message_buf[1399], 0);
    assert_eq!(fb.filename[63], 0);
}

#[test]
fn defaults_large_structs_boxed() {
    // netsplit_packet_t / chain packet: Box, не стек (80 КБ на значение)
    let pkt: Box<netsplit_packet_t> = Box::default();
    assert_eq!(pkt.signature, 0);
    assert_eq!(pkt.count, 0);
    assert_eq!(pkt.index, 0);
    assert_eq!(pkt.data[79981], 0);

    let chain: Box<netsplit_chain_packet_t> = Box::default();
    assert_eq!(chain.id, 0);
    assert_eq!(chain.recieved_v, [0; 8]);
    assert_eq!(chain.received, 0);
    assert_eq!(chain.count, 0);
    assert_eq!(chain.data[79999], 0);
}

#[cfg(target_pointer_width = "64")]
#[test]
fn default_netchan_boxed() {
    // netchan_t ~802 КБ: `Box::default()` материализует временное значение,
    // на тестовом стеке (2 МБ) это stack overflow — крутим в треде с большим стеком.
    let handle = std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let chan: Box<netchan_t> = Box::default();
            do_netchan_default_asserts(&chan);
        })
        .expect("spawn big-stack thread");
    handle.join().expect("netchan default thread");
}

#[cfg(target_pointer_width = "64")]
fn do_netchan_default_asserts(chan: &netchan_t) {
    assert_eq!(chan.sock, netsrc_t::NS_CLIENT);
    assert_eq!(chan.qport, 0);
    assert_eq!(chan.compress, FALSE);
    assert_eq!(chan.rate, 0.0);
    assert_eq!(chan.incoming_sequence, 0);
    assert_eq!(chan.reliable_length, 0);
    assert!(chan.waitlist[0].is_null());
    assert!(chan.fragbufs[1].is_null());
    assert!(chan.incomingbufs[0].is_null());
    assert_eq!(chan.incomingready, [FALSE; MAX_STREAMS]);
    assert_eq!(chan.flow[1].totalbytes, 0);
    assert_eq!(chan.total_received, 0);
    assert_eq!(chan.split, FALSE);
    assert_eq!(chan.maxpacket, 0);
    assert_eq!(chan.netsplit.total_received, 0);
    assert_eq!(chan.netsplit.packets[7].id, 0);
}

#[test]
fn globals_zero_init() {
    // SAFETY: только читаем адреса/значения статик из этого же теста,
    // никто параллельно их не пишет.
    unsafe {
        assert_eq!(std::ptr::addr_of!(net_drop).read(), 0);
        assert!(std::ptr::addr_of!(net_speeds).read().is_null());
        assert!(std::ptr::addr_of!(net_mempool).read().is_null());
        let from = std::ptr::addr_of!(net_from).read();
        assert_eq!(from.port, 0);
        assert_eq!(from.r#type, netadrtype_t::NA_UNUSED);
        let msg = std::ptr::addr_of!(net_message).read();
        assert_eq!(msg.iCurBit, 0);
        assert!(msg.pData.is_null());
        let buf0 = std::ptr::addr_of!(net_message_buffer).read()[NET_MAX_PAYLOAD - 1];
        assert_eq!(buf0, 0);
    }
}

#[test]
fn type_aliases_are_same_types() {
    // typedef-алиасы обязаны быть тождественны тегам структур
    fn same<T>(_: *const T) {}
    same::<netadr_s>(std::ptr::null::<netadr_t>());
    same::<sizebuf_s>(std::ptr::null::<sizebuf_t>());
    same::<fragbuf_s>(std::ptr::null::<fragbuf_t>());
    same::<fragbufwaiting_s>(std::ptr::null::<fragbufwaiting_t>());
    same::<netsplit_chain_packet_s>(std::ptr::null::<netsplit_chain_packet_t>());
    same::<netsplit_packet_s>(std::ptr::null::<netsplit_packet_t>());
    same::<netsplit_s>(std::ptr::null::<netsplit_t>());
    same::<netchan_s>(std::ptr::null::<netchan_t>());
    let _: byte = 0;
    let _: uint = 0;
    let _: integer64 = 0;
    assert_eq!(size_of::<integer64>(), 8);
}

#[test]
fn neutral_decl_only_bodies() {
    // REALIZATION: decl-only функции из netchan.h не паникуют, а дают
    // нейтральный результат (FALSE/0/no-op), тела — в net_chan.c/net_huff.c.
    netchan_init();
    netchan_shutdown();
    huff_init();

    let mut msg = sizebuf_t::new();
    huff_compress_packet(&mut msg, 0);
    huff_decompress_packet(&mut msg, 4);
    assert_eq!(msg.iCurBit, 0);

    // Huff_*_Data(void): нейтрально — буфер и *length не тронуты (identity).
    let mut data = [1u8, 2, 3];
    let mut len = 3usize;
    huff_compress_data(data.as_mut_ptr(), &mut len);
    assert_eq!(len, 3);
    assert_eq!(data, [1, 2, 3]);
    huff_decompress_data(data.as_mut_ptr(), &mut len);
    assert_eq!(len, 3);
    assert_eq!(data, [1, 2, 3]);

    netchan_out_of_band(0, netadr_t::new(), 0, std::ptr::null_mut());
    netchan_out_of_band_print(0, netadr_t::new(), std::ptr::null(), &["x"]);

    // netchan_t ~802 КБ — как в default_netchan_boxed, большой стек.
    let handle = std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let mut chan: Box<netchan_t> = Box::default();
            let mut msg = sizebuf_t::new();
            netchan_setup(netsrc_t::NS_CLIENT, &mut chan, netadr_t::new(), 0);
            assert_eq!(netchan_copy_normal_fragments(&mut chan, &mut msg), FALSE);
            assert_eq!(netchan_copy_file_fragments(&mut chan, &mut msg), FALSE);
            netchan_create_fragments(FALSE, &mut chan, &mut msg);
            assert_eq!(
                netchan_create_file_fragments(FALSE, &mut chan, std::ptr::null()),
                0
            );
            netchan_transmit(&mut chan, 0, std::ptr::null_mut());
            netchan_transmit_bits(&mut chan, 0, std::ptr::null_mut());
            assert_eq!(netchan_process(&mut chan, &mut msg), FALSE);
            netchan_update_progress(&mut chan);
            assert_eq!(netchan_incoming_ready(&mut chan), FALSE);
            assert_eq!(netchan_can_packet(&mut chan), FALSE);
            netchan_frag_send(&mut chan);
            netchan_clear(&mut chan);
            netchan_report_flow(&mut chan);

            let mut from = netadr_t::new();
            let mut buf = [0u8; 4];
            let mut length = 42usize;
            assert_eq!(
                netsplit_get_long(
                    &mut chan.netsplit,
                    &mut from,
                    buf.as_mut_ptr(),
                    &mut length,
                    FALSE
                ),
                FALSE
            );
            assert_eq!(length, 42);
        })
        .expect("spawn big-stack thread");
    handle.join().expect("neutral stub thread");
}
