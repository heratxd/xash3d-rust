# W3-B121 — loader/wine/windows.h

## API / что это

Оригинал: `xash3d/loader/wine/windows.h` (30 строк) — umbrella-заголовок Wine/MPlayer.

Логика оригинала (целиком, без добавок):
- Include guard `MPLAYER_WINDOWS_H` (стр. 1–2, 30).
- Только `#include` (стр. 4–16), определений/функций нет:
  `windef.h`, `winbase.h`, `winuser.h`, `shell.h`, `winreg.h`, `winnetwk.h`,
  `winver.h`, `lzexpand.h`, `shellapi.h`, `ole2.h`, `winnls.h`, `objbase.h`, `winspool.h`.
- Блок `#if 0` (стр. 18–28), в оригинале не компилируется:
  комментарий «Where does this belong? Nobody uses this stuff anyway.» (стр. 19) и
  `KANJISTRUCT { BYTE i; /* much more .... */ }` + три указательных typedef
  `LPKANJISTRUCT` / `NPKANJISTRUCT` / `PKANJISTRUCT` (стр. 20–25).

Rust-аналога `#include` нет, поэтому порт — документированная карта модулей + прямо объявленные типы:

| Имя | Значение / тип | Строки оригинала |
|---|---|---|
| `GUARD_MACRO` | `"MPLAYER_WINDOWS_H"` | 1–2, 30 |
| `WINDEF_H` … `WINSPOOL_H` (13 констант) | имена заголовков по отдельности | 4–16 |
| `INCLUDED_HEADERS` | `&["windef.h", …, "winspool.h"]` в исходном порядке | 4–16 |
| `INCLUDED_HEADER_COUNT` | `13` (= `INCLUDED_HEADERS.len()`) | 4–16 |
| `DISABLED_KANJI_COMMENT` | `"Where does this belong? Nobody uses this stuff anyway."` | 19 |
| `KANJI_BLOCK_IS_DISABLED` | `true` | 18, 28 (`#if 0`) |
| `BYTE` | `u8` | dedup: локальный `windef.h:137` (`unsigned char`) |
| `KANJISTRUCT` | `#[repr(C)] struct { i: BYTE }` — только поле `i`, комментарий `/* much more .... */` сохранён в doc | 20–22 |
| `LPKANJISTRUCT` / `NPKANJISTRUCT` / `PKANJISTRUCT` | `*mut KANJISTRUCT` | 23–25 |

Содержимое включённых заголовков в этот батч не тянется (свои батчи на каждый файл);
функций и исполняемой логики в оригинале нет, ничего сверх перечисленного не добавлено.

## NEEDS

- Ничего. Umbrella сам по себе потребителей в Rust не имеет: интегратору при склейке
  останется решить, маппится ли карта `INCLUDED_HEADERS` на реальные модули-крейты
  `wine/*`, или остаётся документацией.
- `KANJISTRUCT` и алиасы в оригинале под `#if 0` (не компилируются) — перенесены как есть
  и помечены `KANJI_BLOCK_IS_DISABLED`; если интегратор сочтёт активную компенсацию ошибкой,
  достаточно удалить типы, константы карты модулей от этого не зависят.
- `BYTE` — локальный dedup (`u8` из `windef.h:137`); при склейке заменить общим из `windef`.
