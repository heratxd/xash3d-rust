use w1_b043::{
    compress, decompress, huff_compress_data, huff_decompress_data, huff_init, HuffError,
    HUFF_TREE_FREQ, NET_MAX_PAYLOAD,
};

fn unhex(s: &str) -> Vec<u8> {
    assert!(s.len().is_multiple_of(2));
    (0..s.len() / 2)
        .map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap())
        .collect()
}

fn rt(data: &[u8]) {
    let c = compress(data).unwrap();
    assert_eq!(
        decompress(&c).unwrap(),
        data,
        "roundtrip failed len={}",
        data.len()
    );
    // deterministic: same input -> same bytes
    assert_eq!(compress(data).unwrap(), c);
}

/// Exact compressed bytes, produced by a harness compiled from the
/// original C `net_huff.c` (`Huff_CompressData`).
#[test]
fn exact_c_vectors() {
    let cases: &[(&[u8], &str)] = &[
        (b"A", "00018200"),
        (b"AA", "00028201"),
        (b"AB", "0002828400"),
        (b"\x00", "00010000"),
        (b"\xff", "0001ff00"),
        (b"hello world", "000b164cb169ec8720dc2b4e1d13"),
        (b"\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00", "000a00ff01"),
        (
            b"The quick brown fox jumps over the lazy dog",
            "002b2a2c300d011cc7352cc518ac718c8a53b037eec26ec44c81c70eab686c1387c079efb8a580e1e2f48ccdc410f0ea787e61321573",
        ),
    ];
    for (input, hex) in cases {
        let expected = unhex(hex);
        assert_eq!(compress(input).unwrap(), expected, "compress {input:?}");
        assert_eq!(
            decompress(&expected).unwrap(),
            *input,
            "decompress {input:?}"
        );
    }

    // a*100 -> 16 bytes (C vector)
    let input = vec![b'a'; 100];
    let expected = unhex("006486ffffffffffffffffffffffff07");
    assert_eq!(compress(&input).unwrap(), expected);
    assert_eq!(expected.len(), 16);
}

#[test]
fn exact_c_vector_all_bytes() {
    let input: Vec<u8> = (0u16..256).map(|v| v as u8).collect();
    let expected = unhex(concat!(
        "01000000010a30400634c0041c200ee4802ad001c6c00a38020f101ec40369411e501ad4022d",
        "410f301c4c034bc11670185c020fc107083e840fa20bf1816443ba209b900f283a940daa0a75",
        "8126439ba08bd007183c8c0e260bb38145c3aa6093b00b38389c0c2e0a378107c38be083f003",
        "047e043f845e841f446e442fc44ec40f24762437a456a41764666427e446e407147a143b945a",
        "941b546a542bd44ad40b34723433b452b41374627423f442f4030c7c0c3d8c5c8c1d4c6c4c2d",
        "cc4ccc0d2c742c35ac54ac156c646c25ec44ec051c781c399c589c195c685c29dc48dc093c70",
        "3c31bc50bc117c607c21fc40fc0102fe04fe08fa12fc21e44de88bb027e10f22ee44de88ba12",
        "7d21e64cec89b823f10712f624ee48da92bc21654dea8ab425e90b32e664cec89a923d21674c",
        "ee88bc21f9030afa14f628ea52dca1a44d698bb226e50d2aea54d6a8aa525da1a64c6d89ba22",
        "f5051af234e668cad29ca1254d6b8ab624ed093ae274c6e88ad21da1274c6f88be20fd0106fc",
        "0cfa18f232ec61c4cda88b3127e30e26ec4cda98b2326d61c6ccac893923f30616f42cea58d2",
        "b2ac6145cdaa8a3525eb0a36e46ccad892b22d6147ccae883d21fb020ef81cf238e272cce184",
        "cd298b3326e70c2ee85cd2b8a2724de186cc2d893b22f7041ef03ce278c2f28ce105cd2b8a37",
        "24ef083ee07cc2f882f20de107cc2f883f20ff00",
    ));
    assert_eq!(expected.len(), 514);
    assert_eq!(compress(&input).unwrap(), expected);
    assert_eq!(decompress(&expected).unwrap(), input);
}

#[test]
fn roundtrip_empty_and_single_bytes() {
    // C semantics: empty input is a no-op in both directions.
    assert_eq!(compress(b"").unwrap(), Vec::<u8>::new());
    assert_eq!(decompress(b"").unwrap(), Vec::<u8>::new());
    assert_eq!(decompress(&[0, 0]).unwrap(), Vec::<u8>::new());

    for v in 0u16..=255 {
        let data = [v as u8];
        assert_eq!(decompress(&compress(&data).unwrap()).unwrap(), data);
    }
}

#[test]
fn roundtrip_various() {
    rt(b"a");
    rt(b"hello world");
    rt(b"The quick brown fox jumps over the lazy dog");
    rt(&[b'a'; 100]);
    rt(&vec![b'a'; 20_000]);
    rt(&vec![0u8; 5_000]);
    rt(&[0xFFu8; 1_000]);

    let abc: Vec<u8> = b"abc".iter().copied().cycle().take(15_000).collect();
    let c = compress(&abc).unwrap();
    assert!(c.len() < abc.len(), "repetitive input should shrink");
    assert_eq!(decompress(&c).unwrap(), abc);

    let forward: Vec<u8> = (0u16..256).map(|v| v as u8).collect();
    rt(&forward);
    let reverse: Vec<u8> = forward.iter().rev().copied().collect();
    rt(&reverse);

    // every byte value repeated, and long runs of each
    let mut mixed = Vec::new();
    for v in 0u16..256 {
        mixed.extend(std::iter::repeat_n(v as u8, (v % 17) as usize + 1));
    }
    rt(&mixed);

    // largest length that fits the 16-bit header
    rt(&vec![b'z'; 65_535]);
}

fn lcg_bytes(n: usize, seed: u32) -> Vec<u8> {
    let mut state = seed;
    (0..n)
        .map(|_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 24) as u8
        })
        .collect()
}

#[test]
fn roundtrip_pseudorandom() {
    rt(&lcg_bytes(1, 1));
    rt(&lcg_bytes(256, 42));
    rt(&lcg_bytes(1_000, 0x1234_5678));
    rt(&lcg_bytes(10_000, 0xDEAD_BEEF));

    // small alphabet -> should actually compress after adaptation
    let mut state = 7u32;
    let data: Vec<u8> = (0..5_000)
        .map(|_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            b'a' + ((state >> 24) % 8) as u8
        })
        .collect();
    let c = compress(&data).unwrap();
    assert!(c.len() < data.len());
    assert_eq!(decompress(&c).unwrap(), data);
}

#[test]
fn header_wraps_at_65536_like_c() {
    // C stores (len >> 8) as a single byte; document the wrap faithfully.
    let data = vec![b'a'; 65_536];
    let c = compress(&data).unwrap();
    assert_eq!(&c[..2], &[0, 0]);
    assert_eq!(decompress(&c).unwrap(), Vec::<u8>::new());
}

#[test]
fn errors() {
    assert_eq!(
        compress(&vec![0u8; NET_MAX_PAYLOAD]),
        Err(HuffError::InputTooLarge)
    );
    assert_eq!(decompress(&[0x00]), Err(HuffError::Truncated));
    assert_eq!(decompress(&[0, 5]), Err(HuffError::Truncated));

    let good = compress(b"hello world, this is a test of truncation").unwrap();
    let cut = &good[..good.len() / 2];
    assert_eq!(decompress(cut), Err(HuffError::Truncated));
}

#[test]
fn inplace_c_style_api() {
    let mut buf = vec![0u8; 1024];
    buf[..11].copy_from_slice(b"hello world");
    let mut len = 11usize;
    huff_compress_data(&mut buf, &mut len);
    assert_eq!(
        &buf[..len],
        unhex("000b164cb169ec8720dc2b4e1d13").as_slice()
    );
    huff_decompress_data(&mut buf, &mut len);
    assert_eq!(&buf[..len], b"hello world");

    // empty: C no-op
    let mut len0 = 0usize;
    huff_compress_data(&mut buf, &mut len0);
    assert_eq!(len0, 0);
    huff_decompress_data(&mut buf, &mut len0);
    assert_eq!(len0, 0);

    // >= NET_MAX_PAYLOAD: C no-op
    let mut big = vec![7u8; NET_MAX_PAYLOAD];
    let mut len_big = NET_MAX_PAYLOAD;
    huff_compress_data(&mut big, &mut len_big);
    assert_eq!(len_big, NET_MAX_PAYLOAD);
    assert!(big.iter().all(|&b| b == 7));
}

#[test]
fn static_freq_table_and_init() {
    assert_eq!(HUFF_TREE_FREQ.len(), 256);
    assert_eq!(HUFF_TREE_FREQ[0], 0x3D1CB);
    assert_eq!(HUFF_TREE_FREQ[255], 0x034C0);
    assert_eq!(HUFF_TREE_FREQ.iter().sum::<i32>(), 1_053_340);

    let a = huff_init();
    let b = huff_init();
    assert!(
        std::ptr::eq(a, b),
        "huff_init must build the tree only once"
    );
}
