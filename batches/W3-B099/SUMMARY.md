# W3-B099 — `xash3d/loader/wine/avifmt.h` → Rust (crate `w3_b099`)

## Файлы
- `Cargo.toml` — package `w3_b099`, edition 2021, zero dependencies.
- `src/lib.rs` — порт + `#[cfg(test)]` (6 тестов).
- `SUMMARY.md` — этот файл.

Источник: 240 строк (Wine/MPlayer AVI format). Описание RIFF-формы AVI
(RIFF/hdrl/avih/strl/strh/strf/movi/rec, chunk-типы ##db/##dc/##pc/##wb) —
только комментарий оригинала, в код не переносилось.

## ⚠ Расхождение / решение (RECT, DWORD)
- Локальный `windef.h` дерева: `tagRECT` = `short[4]` (стр. 601–607) →
  `AVIStreamHeader` был бы 56 байт; `DWORD = unsigned long` (LP64 = 64 бита).
- Канонический Win32/AVI wire: `RECT` = `LONG[4]`, `DWORD` = 32 бита →
  `AVIStreamHeader` = 64 байта, `MainAVIHeader` = 56, `AVIINDEXENTRY` = 16.
- Выбран канонический вариант; центральная склейка может решить иначе
  (NEEDS-1) — тогда RECT → `i16` ×4 и размер strh 64 → 56.

## API done (50 публичных items = 7 типов + 36 const + 7 const fn)
- **Типы (7)**: `FOURCC=DWORD`, `TWOCC=WORD` (свои, из файла);
  dep DEDUP(windef): `BYTE=u8`, `WORD=u16`, `DWORD=u32`, `LONG=i32`,
  `RECT` (repr(C), поля left/top/right/bottom: LONG).
- **Структуры `repr(C)` (3)**: `MainAVIHeader` (11 полей, dwReserved[4]),
  `AVIStreamHeader` (14 полей, rcFrame: RECT), `AVIINDEXENTRY` (4 поля);
  все Debug+Clone+Copy+PartialEq+Eq+Default, размеры 56/64/16.
- **Const (36)**: FOURCC ×18 (`formtypeAVI`, `listtypeAVIHEADER`,
  `ckidAVIMAINHDR`, `listtypeSTREAMHEADER`, `ckidSTREAMHEADER`,
  `ckidSTREAMFORMAT`, `ckidSTREAMHANDLERDATA`, `ckidSTREAMNAME`,
  `listtypeAVIMOVIE`, `listtypeAVIRECORD`, `ckidAVINEWINDEX`,
  `streamtypeVIDEO/AUDIO/MIDI/TEXT`, `ckidAVIPADDING`, `FOURCC_RIFF`,
  `FOURCC_LIST`); TWOCC ×4 (`cktypeDIBbits/DIBcompressed/PALchange/WAVEbytes`);
  `AVIF_*` ×6, `AVI_HEADERSIZE=2048`, `AVISF_*` ×2, `AVIIF_*` ×4,
  `AVISTREAMREAD_CONVENIENT=-1` (LONG).
- **`const fn` (7)** (C-макросы → snake_case): `mmio_fourcc` (ch0|ch1<<8|ch2<<16|ch3<<24),
  `avi_two_cc`, `from_hex`, `to_hex`, `stream_from_fourcc`
  (LOBYTE/HIBYTE/LOWORD заинлайнены), `twocc_from_fourcc` (=HIWORD),
  `make_avi_ckid` (MAKEAVICKID; MAKELONG из windef заинлайнен, результат FOURCC).
  Имена C-констант/полей сохранены 1:1 (`#![allow(non_snake_case, non_upper_case_globals)]`).

## Stub / не портированным
- Windef-хелперы `LOBYTE/HIBYTE/LOWORD/HIWORD/MAKELONG` не экспортируются —
  заинлайнены внутри макросов этого файла (NEEDS-3).
- Palette-change chunk: в оригинале только комментарий-заголовок (стр. 235–238),
  структуры нет — портить нечего.
- `#pragma warning(disable:4200)`, гарды `MPLAYER_AVIFMT_H/MPLAYER_NOAVIFMT_H`,
  ветка `MPLAYER_MSACM_H` — игнорируются, как в C без MSVC.

## NEEDS
1. Решение по RECT/DWORD (см. ⚠ выше): канонический Win32 (`LONG/i32`, `u32`)
   vs буквальный локальный `windef.h` (`short`, `unsigned long`).
2. Центральная склейка DEDUP(windef): `BYTE/WORD/DWORD/LONG/RECT` заменить
   общими типами windef-порта (здесь локальные копии с меткой DEDUP).
3. При необходимости вынести `lobyte/hibyte/loword/hiword/make_long` из
   windef-порта и переиспользовать в макросах вместо инлайна.
4. Парсер AVI-потока (RIFF/chunk walk, avih/strh/strf, idx1) в файле нет —
   не портирован, только format-типы/константы.

## Проверка
PASS 1: только запись файлов, `cargo test` не запускался (центральный тест —
у оркестратора). Тесты в lib.rs (6): порядок байт FOURCC и значения
RIFF/LIST/JUNK/vids/rec , TWOCC, hex/stream/ckid roundtrip (MAKEAVICKID ↔
StreamFromFOURCC/TWOCCFromFOURCC), размеры структур 56/64/16/16, все
флаги/константы, Default=0.
