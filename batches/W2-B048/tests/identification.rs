use w2_b048::*;

// Good serials under ID_VerifyHEX (remember: first char is skipped).
// "x9afq": examined 9,a,f,q -> non-monotonic, 3 distinct classes.
const GOOD1: &[u8] = b"x9afq";
// "z19af": examined 1,9,a,f -> non-monotonic, 4 distinct classes.
const GOOD2: &[u8] = b"z19af";
// CPU slice after "Serial": "\t\t: x19afzz" -> examined x,1,9,a,f,z,z.
const CPUINFO: &[u8] = b"model name\t: fake\nSerial\t\t: x19afzz\nflags\t\t: fpu\n";
const CPU_SLICE: &[u8] = b"\t\t: x19afzz";

fn fs_with_cpu() -> MemFs {
    let mut fs = MemFs::new();
    fs.insert_file(PROC_CPUINFO_PATH, CPUINFO.to_vec());
    fs
}

#[test]
fn crc32_raw_is_unfinalized_standard_crc() {
    assert_eq!(crc32_raw(b"123456789"), 0x340B_C6D9);
    assert_eq!(crc32_raw(b""), 0xFFFF_FFFF);
}

#[test]
fn bloom_process_bounds_and_str_nul() {
    assert_eq!(bloom_filter_process(b""), 0);
    assert_eq!(bloom_filter_process(&[b'a'; 513]), 0);
    assert_ne!(bloom_filter_process(&[b'a'; 512]), 0);
    assert_eq!(bloom_filter_process_sized(b"abc", 0), 0);
    assert_eq!(bloom_filter_process_sized(b"abc", 600), 0);
    assert_eq!(
        bloom_filter_process_sized(b"abcdef", 3),
        bloom_filter_process(b"abc")
    );
    // ProcessStr stops at NUL (Q_strlen).
    assert_eq!(
        bloom_filter_process_str("ab\0cd"),
        bloom_filter_process_str("ab")
    );
    assert_eq!(bloom_filter_weight(0), 0);
    assert_eq!(bloom_filter_weight(0b1011), 3);
    assert_eq!(bloom_filter_weight(u64::MAX), 64);
}

#[test]
fn bloom_contains_and_args() {
    let f = bloom_filter_process_str("hello");
    assert_ne!(f, 0);
    assert!(bloom_filter_contains_string(f, "hello"));
    assert!(!bloom_filter_contains_string(f, "completely-different"));
    // C quirk: empty value is trivially contained.
    assert!(bloom_filter_contains_string(0, ""));
    assert_eq!(bloom_filter_from_args(&[]), (0, 0));
    let (w, v) = bloom_filter_from_args(&["a", "b"]);
    assert_eq!(v, bloom_filter_process_str("a") | bloom_filter_process_str("b"));
    assert_eq!(w, bloom_filter_weight(v));
    let out = bloom_filter_command_output(&["a"]);
    assert_eq!(out, format!("{} {:016X}\n", bloom_filter_weight(bloom_filter_process_str("a")), bloom_filter_process_str("a")));
}

#[test]
fn verify_hex_cases_including_first_char_skip() {
    assert!(!verify_hex(""));
    assert!(!verify_hex("a"));
    assert!(!verify_hex("1122334455")); // monotone after skipped '1'
    assert!(!verify_hex("AAAABBBB")); // uppercase folded, still monotone
    assert!(verify_hex("19af")); // skip '1': 9,a,f -> 3 classes, jumps
    assert!(verify_hex("x9afq"));
    assert!(!verify_hex("9af")); // skip '9': only a,f -> 2 classes
    assert!(verify_hex("0a1b2c"));
    assert!(verify_hex("0123456789abcdef"));
    assert!(!verify_hex("gggg")); // no hex digits at all
    assert!(!verify_hex_bytes(b"xx\0x9af")); // scan stops at embedded NUL
    assert!(verify_hex_bytes(b"\0x9af")); // idx0 skipped whatever it is
}

#[test]
fn verify_hex_command_output_good_bad() {
    assert_eq!(verify_hex_command_output("x9af"), "Good\n");
    assert_eq!(verify_hex_command_output("1122"), "Bad\n");
}

#[test]
fn process_file_fake_fs() {
    let mut fs = MemFs::new();
    fs.insert_file("/s/good", GOOD1.to_vec());
    fs.insert_file("/s/bad", b"112233".to_vec());
    fs.insert_file("/s/empty", Vec::new());

    let mut v = 0;
    assert!(process_file(&fs, &mut v, "/s/good"));
    assert_eq!(v, bloom_filter_process(GOOD1));

    let mut v = 0;
    assert!(!process_file(&fs, &mut v, "/s/bad"));
    assert!(!process_file(&fs, &mut v, "/s/empty"));
    assert!(!process_file(&fs, &mut v, "/s/missing"));
    assert_eq!(v, 0);
}

#[test]
fn process_cpu_info_fake_fs() {
    let fs = fs_with_cpu();
    let mut v = 0;
    assert!(process_cpu_info(&fs, &mut v));
    assert_eq!(v, bloom_filter_process(CPU_SLICE));

    let mut fs2 = MemFs::new();
    fs2.insert_file(PROC_CPUINFO_PATH, b"no serial here\n".to_vec());
    let mut v = 0;
    assert!(!process_cpu_info(&fs2, &mut v));

    let mut fs3 = MemFs::new();
    fs3.insert_file(PROC_CPUINFO_PATH, b"Serial\t: 112233\n".to_vec());
    assert!(!process_cpu_info(&fs3, &mut v));

    assert!(!process_cpu_info(&MemFs::new(), &mut v));
}

#[test]
fn validate_net_device_always_false_upstream_bug() {
    let mut fs = MemFs::new();
    for dev in ["eth0", "ccmni0", "ifb0", "ccmni", "ifb"] {
        fs.insert_file(
            &format!("/sys/class/net/{}/addr_assign_type", dev),
            b"0\n".to_vec(),
        );
        fs.insert_file(
            &format!("/sys/class/net/{}/address", dev),
            GOOD1.to_vec(),
        );
        assert!(!validate_net_device(&fs, dev), "dev={}", dev);
    }
    fs.insert_dir(
        SYS_CLASS_NET_PREFIX,
        vec!["eth0".into(), "ccmni0".into(), "ifb0".into()],
    );
    let mut v = 0;
    assert_eq!(process_net_devices(&fs, &mut v), 0);
    assert_eq!(v, 0);
    assert_eq!(check_net_devices(&fs, u64::MAX), 0);
}

#[test]
fn process_and_check_files_fake_fs() {
    let mut fs = MemFs::new();
    fs.insert_dir(SYS_BLOCK_PREFIX, vec!["sda".into(), ".".into(), "..".into(), "sdb".into()]);
    fs.insert_file("/sys/block/sda/device/cid", GOOD1.to_vec());
    fs.insert_file("/sys/block/sdb/device/cid", GOOD2.to_vec());

    let mut v = 0;
    assert_eq!(process_files(&fs, &mut v, SYS_BLOCK_PREFIX, BLOCK_CID_POSTFIX), 2);
    assert_eq!(v, bloom_filter_process(GOOD1) | bloom_filter_process(GOOD2));
    assert_eq!(check_files(&fs, v, SYS_BLOCK_PREFIX, BLOCK_CID_POSTFIX), 2);
    assert_eq!(check_files(&fs, 0, SYS_BLOCK_PREFIX, BLOCK_CID_POSTFIX), 0);

    let mut empty = MemFs::new();
    empty.insert_dir(SYS_BLOCK_PREFIX, vec![]);
    assert_eq!(process_files(&empty, &mut v, SYS_BLOCK_PREFIX, BLOCK_CID_POSTFIX), 0);
    assert_eq!(check_files(&empty, v, SYS_BLOCK_PREFIX, BLOCK_CID_POSTFIX), 0);
}

#[test]
fn generate_and_check_raw_id_linux() {
    let mut fs = fs_with_cpu();
    fs.insert_dir(SYS_BLOCK_PREFIX, vec!["sda".into()]);
    fs.insert_file("/sys/block/sda/device/cid", GOOD1.to_vec());
    fs.insert_dir(SYS_CLASS_NET_PREFIX, vec!["eth0".into()]);
    fs.insert_file("/sys/class/net/eth0/address", GOOD2.to_vec());

    let generated = generate_raw_id(&fs);
    // cpu + block only; net never passes validation (upstream bug)
    assert_eq!(generated, bloom_filter_process(CPU_SLICE) | bloom_filter_process(GOOD1));
    // cpu(1) + block(1) subsets; net contributes 0
    assert_eq!(check_raw_id(&fs, generated), 2);
    assert_eq!(check_id_value(&fs, generated), generated);
    assert_eq!(check_id_value(&fs, u64::MAX), 0); // weight 64 > MAXBITS_CHECK
}

#[test]
fn check_id_value_rejects_unknown_hardware() {
    let fs = MemFs::new();
    let id = bloom_filter_process(GOOD1);
    assert_ne!(id, 0);
    assert_eq!(check_id_value(&fs, id), 0);
    assert_eq!(check_raw_id(&fs, id), 0);
}

#[test]
fn raw_id_sources_android_ios_wmic() {
    let empty = MemFs::new();
    let src = RawIdSources {
        android_id: Some("x9afq".into()),
        ios_udid: None,
        wmic_outputs: vec![],
    };
    assert_eq!(
        generate_raw_id_with_sources(&empty, &src),
        bloom_filter_process_str("x9afq")
    );
    // Android id failing VerifyHEX is skipped, iOS UDID is not checked in C.
    let src = RawIdSources {
        android_id: Some("112233".into()),
        ios_udid: Some("112233".into()),
        wmic_outputs: vec![],
    };
    assert_eq!(
        generate_raw_id_with_sources(&empty, &src),
        bloom_filter_process_str("112233")
    );
    assert_eq!(check_raw_id_with_sources(&empty, bloom_filter_process_str("112233"), &src), 1);
}

#[test]
fn wmic_text_processing() {
    let out = "SerialNumber\nx9afq\n112233\nz19af\n";
    let mut v = 0;
    assert_eq!(process_wmic_text(&mut v, out), 2);
    assert_eq!(v, bloom_filter_process_str("x9afq") | bloom_filter_process_str("z19af"));
    assert_eq!(check_wmic_text(v, out), 2);
    assert_eq!(check_wmic_text(0, out), 0);
    assert_eq!(process_wmic_text(&mut 0, ""), 0);
}

#[test]
fn md5_vectors() {
    assert_eq!(md5_hex(b""), "d41d8cd98f00b204e9800998ecf8427e");
    assert_eq!(md5_hex(b"abc"), "900150983cd24fb0d6963f7d28e17f72");
    assert_eq!(
        md5_hex(b"The quick brown fox jumps over the lazy dog"),
        "9e107d9d372bb6826bd81d3542a419d6"
    );
    assert_eq!(
        md5_hex(b"12345678901234567890123456789012345678901234567890123456789012345678901234567890"),
        "57edf4a22be3c955ac49da2e2107b67a"
    );
    let h = md5_hex_of_id(0);
    assert_eq!(h.len(), 32);
    assert_eq!(h, md5_hex(&0u64.to_le_bytes()));
}

#[test]
fn parse_and_format_hex_id() {
    assert_eq!(parse_hex_id(b"00000000000000FF"), Some(0xFF));
    assert_eq!(parse_hex_id(b"  ff"), Some(0xFF));
    assert_eq!(parse_hex_id(b"0xAB"), Some(0xAB));
    assert_eq!(parse_hex_id(b"-1"), Some(u64::MAX));
    assert_eq!(parse_hex_id(b"zzzz"), None);
    assert_eq!(parse_hex_id(b""), None);
    // %016 width: only first 16 chars consumed
    assert_eq!(parse_hex_id(b"10000000000000000"), Some(0x1000_0000_0000_0000));
    assert_eq!(format_hex_id(0xFF), "00000000000000FF");
    assert_eq!(parse_hex_id(format_hex_id(0xDEAD_BEEF).as_bytes()), Some(0xDEAD_BEEF));
    // xor roundtrip used by ID_Init persistence
    let id: u64 = 0x1234_5678_9ABC_DEF0;
    assert_eq!(parse_hex_id(format_hex_id(id ^ SYSTEM_XOR_MASK).as_bytes()).unwrap() ^ SYSTEM_XOR_MASK, id);
    assert_eq!(parse_hex_id(format_hex_id(id ^ GAME_XOR_MASK).as_bytes()).unwrap() ^ GAME_XOR_MASK, id);
}

#[test]
fn atoi_bytes_cases() {
    assert_eq!(atoi_bytes(b"0\n"), 0);
    assert_eq!(atoi_bytes(b" 1x"), 1);
    assert_eq!(atoi_bytes(b"-3"), -3);
    assert_eq!(atoi_bytes(b"abc"), 0);
    assert_eq!(atoi_bytes(b""), 0);
}

#[test]
fn init_linux_generates_and_persists() {
    let mut fs = fs_with_cpu();
    fs.insert_dir(SYS_BLOCK_PREFIX, vec!["sda".into()]);
    fs.insert_file("/sys/block/sda/device/cid", GOOD1.to_vec());

    let mut idn = Identification::new();
    assert_eq!(idn.get_md5(), "");
    idn.init_linux(&mut fs, Some("/home/t"));
    let raw = idn.raw_id();
    assert_ne!(raw, 0);
    assert_eq!(raw, bloom_filter_process(CPU_SLICE) | bloom_filter_process(GOOD1));
    assert_eq!(idn.get_md5(), md5_hex_of_id(raw));
    assert_eq!(idn.id_md5(), md5_hex_of_id(raw));

    let sys = fs.read_bytes("/home/t/.config/.xash_id").expect("system id written");
    assert_eq!(parse_hex_id(&sys).unwrap() ^ SYSTEM_XOR_MASK, raw);
    let game = fs.read_bytes(".xash_id").expect("game id written");
    assert_eq!(parse_hex_id(&game).unwrap() ^ GAME_XOR_MASK, raw);

    // Re-init on the same FS reads the system file and validates against
    // the same hardware, preserving the id.
    let mut idn2 = Identification::new();
    idn2.init_linux(&mut fs, Some("/home/t"));
    assert_eq!(idn2.raw_id(), raw);
}

#[test]
fn init_linux_reads_game_id_when_no_system_file() {
    let mut fs = fs_with_cpu();
    let cpu_filter = bloom_filter_process(CPU_SLICE);
    fs.insert_file(".xash_id", format_hex_id(cpu_filter ^ GAME_XOR_MASK).into_bytes());

    let mut idn = Identification::new();
    idn.init_linux(&mut fs, Some("/home/t"));
    assert_eq!(idn.raw_id(), cpu_filter);
    // system id gets (re)written even on this path
    let sys = fs.read_bytes("/home/t/.config/.xash_id").expect("system id written");
    assert_eq!(parse_hex_id(&sys).unwrap() ^ SYSTEM_XOR_MASK, cpu_filter);
}

#[test]
fn init_linux_without_home_still_generates_and_writes_game() {
    let mut fs = fs_with_cpu();
    let mut idn = Identification::new();
    idn.init_linux(&mut fs, None);
    assert_eq!(idn.raw_id(), bloom_filter_process(CPU_SLICE));
    assert!(fs.exists(".xash_id"));
    assert!(!fs.exists("/home/t/.config/.xash_id"));
}

#[test]
fn custom_client_id_semantics() {
    let mut idn = Identification::new();
    idn.set_custom_client_id(None);
    assert_eq!(idn.get_md5(), "");
    idn.set_custom_client_id(Some("my-id"));
    assert_eq!(idn.get_md5(), "my-id");
    idn.set_custom_client_id(None); // NULL guard: unchanged
    assert_eq!(idn.get_md5(), "my-id");
    idn.set_custom_client_id(Some("")); // clears override
    let long = "a".repeat(300);
    idn.set_custom_client_id(Some(&long));
    assert_eq!(idn.custom_id().len(), MAX_STRING - 1);
}

#[test]
fn std_fs_missing_paths() {
    let fs = StdFs;
    assert!(!fs.exists("/definitely/not/a/real/path/xyz"));
    assert_eq!(fs.read_bytes("/definitely/not/a/real/path/xyz"), None);
    assert!(fs.list_dir("/definitely/not/a/real/path").is_empty());
}

#[test]
fn memfs_exists_and_write() {
    let mut fs = MemFs::new();
    assert!(!fs.exists("/a"));
    assert!(fs.write_bytes("/a", b"data"));
    assert!(fs.exists("/a"));
    assert_eq!(fs.read_bytes("/a").unwrap(), b"data".to_vec());
    fs.insert_dir("/d", vec!["x".into()]);
    assert!(fs.exists("/d"));
    assert_eq!(fs.list_dir("/d"), vec!["x".to_string()]);
}
