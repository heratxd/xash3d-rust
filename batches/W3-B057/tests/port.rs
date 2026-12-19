//! Трассировки `getbits.h` вручную по C-формулам.

use w3_b057::*;

/// 0xAB 0xCD 0xEF 0x11 побитно:
/// 10101011 11001101 11101111 00010001
#[test]
fn getbits_12_then_8() {
    let mut buf = [0xAB, 0xCD, 0xEF, 0x11];
    let mut fr = GetbitsFrame::new(&mut buf);
    // Первые 12 бит: 101010111100 = 0xABC.
    assert_eq!(getbits(&mut fr, 12), 0xABC);
    assert_eq!(fr.wordpointer_index(), 1);
    assert_eq!(fr.bitindex, 4);
    // Локальный rval: ultmp не тронут.
    assert_eq!(fr.ultmp, 0);
    // Следующие 8 бит (CD[3..0]=1101, EF[7..4]=1110): 11011110 = 0xDE.
    assert_eq!(fr.getbits(8), 0xDE);
    assert_eq!(fr.wordpointer_index(), 2);
    assert_eq!(fr.bitindex, 4);
}

#[test]
fn getbits_24_and_0() {
    let mut buf = [0xAB, 0xCD, 0xEF];
    let mut fr = GetbitsFrame::new(&mut buf);
    assert_eq!(fr.getbits(24), 0xABCDEF);
    assert_eq!(fr.wordpointer_index(), 3);
    assert_eq!(fr.bitindex, 0);

    let mut buf2 = [0xAB, 0xCD, 0xEF];
    let mut fr2 = GetbitsFrame::with_position(&mut buf2, 0, 4);
    // nob = 0: (24-bit value) >> 24 == 0, позиция не меняется.
    assert_eq!(fr2.getbits(0), 0);
    assert_eq!(fr2.wordpointer_index(), 0);
    assert_eq!(fr2.bitindex, 4);
}

#[test]
fn getbits_fast_4_and_8() {
    let mut buf = [0xAB, 0xCD];
    let mut fr = GetbitsFrame::new(&mut buf);
    // Верхние 4 бита 0xAB = 1010.
    assert_eq!(getbits_fast(&mut fr, 4), 0xA);
    assert_eq!(fr.ultmp, 0xA);
    assert_eq!(fr.wordpointer_index(), 0);
    assert_eq!(fr.bitindex, 4);
    // AB[3..0]=1011, CD[7..4]=1100 -> 10111100 = 0xBC.
    assert_eq!(fr.getbits_fast(8), 0xBC);
    assert_eq!(fr.wordpointer_index(), 1);
    assert_eq!(fr.bitindex, 4);
}

#[test]
fn getbits_fast_truncates_first_byte_to_byte() {
    // bitindex=7, nob=1: (byte)(0xFF << 7) = 0x80; 0x80 << 1 >> 8 = 1.
    let mut buf = [0xFF, 0x00];
    let mut fr = GetbitsFrame::with_position(&mut buf, 0, 7);
    assert_eq!(fr.getbits_fast(1), 1);
    assert_eq!(fr.wordpointer_index(), 1);
    assert_eq!(fr.bitindex, 0);
}

#[test]
fn get1bit_sequence() {
    // 0xA0 = 1010_0000.
    let mut buf = [0xA0, 0x00];
    let mut fr = GetbitsFrame::new(&mut buf);
    let bits: Vec<Byte> = (0..8).map(|_| fr.get1bit()).collect();
    assert_eq!(bits, vec![1, 0, 1, 0, 0, 0, 0, 0]);
    assert_eq!(fr.uctmp, 0);
    assert_eq!(fr.wordpointer_index(), 1);
    assert_eq!(fr.bitindex, 0);
}

#[test]
fn skipbits_8_and_0() {
    let mut buf = [0xAB, 0xCD, 0xEF];
    let mut fr = GetbitsFrame::with_position(&mut buf, 0, 4);
    // Пропущенное значение как в getbits: AB[3..0]+CD[7..4] = 0xBC.
    assert_eq!(skipbits(&mut fr, 8), 0xBC);
    assert_eq!(fr.ultmp, 0xBC);
    assert_eq!(fr.wordpointer_index(), 1);
    assert_eq!(fr.bitindex, 4);

    let mut buf2 = [0xAB, 0xCD, 0xEF];
    let mut fr2 = GetbitsFrame::new(&mut buf2);
    assert_eq!(fr2.skipbits(0), 0);
    assert_eq!(fr2.wordpointer_index(), 0);
    assert_eq!(fr2.bitindex, 0);
}

#[test]
fn backbits_and_getbitoffset() {
    let mut buf = [0xAB, 0xCD, 0xEF];
    // Позиция 2 байта + 4 бита = бит 20.
    let mut fr = GetbitsFrame::with_position(&mut buf, 2, 4);
    assert_eq!(getbitoffset(&fr), 4);
    // Назад на 10: бит 10 = байт 1, bitindex 2 (арифметический >>3).
    backbits(&mut fr, 10);
    assert_eq!(fr.wordpointer_index(), 1);
    assert_eq!(fr.bitindex, 2);
    assert_eq!(fr.getbitoffset(), 6);
    // Ещё назад на 2: бит 8 = байт 1, bitindex 0.
    fr.backbits(2);
    assert_eq!(fr.wordpointer_index(), 1);
    assert_eq!(fr.bitindex, 0);
    assert_eq!(fr.getbitoffset(), 0);
}

#[test]
fn getbyte_advances() {
    let mut buf = [0x11, 0x22, 0x33];
    let mut fr = GetbitsFrame::new(&mut buf);
    assert_eq!(getbyte(&mut fr), 0x11);
    assert_eq!(fr.getbyte(), 0x22);
    assert_eq!(fr.wordpointer_index(), 2);
    assert_eq!(fr.wordpointer(), &[0x33]);
    fr.wordpointer_mut()[0] = 0x44;
    assert_eq!(fr.getbyte(), 0x44);
}

#[test]
fn refresh_mask_fills_to_bitshift() {
    let src = [1u8, 2, 3, 4, 5, 6, 7, 8, 9];
    let mut buf = src;
    let mut fr = GetbitsFrame::new(&mut buf);
    let mut mask: Ulong = 0;
    let mut num: i32 = 0;
    let mut part2remain: i32 = 100;
    refresh_mask(&mut fr, &mut mask, &mut num, &mut part2remain);
    let nbytes = (BITSHIFT / 8) as usize;
    assert_eq!(num, BITSHIFT as i32);
    assert_eq!(part2remain, 100 - BITSHIFT as i32);
    assert_eq!(fr.wordpointer_index(), nbytes as isize);
    let mut expected: Ulong = 0;
    for (i, b) in src.iter().take(nbytes).enumerate() {
        expected |= (*b as Ulong).wrapping_shl(BITSHIFT - 8 * i as u32);
    }
    assert_eq!(mask, expected);

    // num уже >= BITSHIFT — no-op, ни одного getbyte.
    let mut mask2: Ulong = 0xDEAD;
    let mut num2 = BITSHIFT as i32;
    let mut part2 = 7;
    fr.refresh_mask(&mut mask2, &mut num2, &mut part2);
    assert_eq!(mask2, 0xDEAD);
    assert_eq!(num2, BITSHIFT as i32);
    assert_eq!(part2, 7);
    assert_eq!(fr.wordpointer_index(), nbytes as isize);
}

#[test]
fn refresh_mask_long_negative_mask() {
    // layer3.c: mask типа long; старший бит маски => отрицательное long.
    let mut buf = [0xFFu8, 0, 0, 0, 0, 0, 0, 0];
    let mut fr = GetbitsFrame::new(&mut buf);
    let mut mask: Long = 0;
    let mut num: i32 = 0;
    let mut part2remain: i32 = 0;
    refresh_mask_long(&mut fr, &mut mask, &mut num, &mut part2remain);
    assert_eq!(num, BITSHIFT as i32);
    assert_eq!(part2remain, -(BITSHIFT as i32));
    assert!(mask < 0);
}

#[test]
fn wordpointer_write_then_read() {
    // Паттерн layer3.c (bitreservoir): запись через wordpointer.
    let mut buf = [0u8, 0, 0];
    let mut fr = GetbitsFrame::new(&mut buf);
    fr.wordpointer_mut()[0] = 0xAB;
    fr.wordpointer_mut()[1] = 0xCD;
    fr.wordpointer_mut()[2] = 0xEF;
    assert_eq!(fr.getbits(24), 0xABCDEF);
}

#[test]
#[should_panic]
fn getbits_requires_three_byte_lookahead() {
    // В C чтение wp[2] за концом — UB; здесь panic среза.
    let mut buf = [0xAB, 0xCD];
    let mut fr = GetbitsFrame::new(&mut buf);
    let _ = fr.getbits(8);
}
