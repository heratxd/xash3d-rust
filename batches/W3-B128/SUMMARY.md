# W3-B128 — mainui/BMPUtils.h

Оригинал: `xash3d/mainui/BMPUtils.h` (178 строк) — single-header BMP library (© 2018 a1batross, GPL).
Порт: `src/lib.rs`, zero deps, edition 2021. Полевые имена, порядок полей и packed-раскладка — как в C.

## API

| Имя | Что | Строки оригинала |
|---|---|---|
| `BI_SIZE` | `const u32 = 40` (`#define BI_SIZE 40`) | 22 |
| `word` | dedup-алиас `u16` (`typedef unsigned short word` — прямо в этом файле; дубль: `common/const.h:745`) | 23 |
| `byte` / `uint` | dedup-алиасы `u8` / `u32` (в заголовке не объявлены, приходят извне: `extdll_menu.h:79-80`, `xash3d_types.h:4`, `common.h:133`) | — (внешние) |
| `bmp_t` | `#[repr(C, packed(1))]`, 54 байта: `id:[i8;2]`, `fileSize/reserved0/bitmapDataOffset/bitmapHeaderSize/width:u32`, `height:i32`, `planes/bitsPerPixel:u16`, `compression/bitmapDataSize/hRes/vRes/colors/importantColors:u32` | 25–43 |
| `bmp_t::to_bytes` / `from_bytes` | адаптеры сериализации packed-заголовка ↔ 54 байта LE (в C это `memcpy`/`(bmp_t*)data`); паника при <54 байт вместо UB | 85, 110, 156 |
| `rgbquad_t` | packed 4 байта, порядок `b, g, r, reserved` | 45–51 |
| `CBMP::LoadFile` / `load_file` | `&CStr -> Option<CBMP>`, реализация в REALIZATION PASS ниже: `std::fs::read` + валидация через `bmp_t::from_bytes` + `CBMP::new` + memcpy байтов файла | 57 (+ `Utils.cpp:384–411`) |
| `CBMP::new(w,h)` | конструктор: `width=(w+3)&~3`, `bitmapDataOffset=54`, всегда RGBA32 (`planes=1`, `bitsPerPixel=32`, `colors=0` т.к. `pixel_size==4`), буфер `fileSize`, текстура занулена | 59–87 |
| `CBMP::Increase` / `increase` | старые строки копируются в конец новой текстуры (текскоды остаются валидны); `assert` на неуменьшение — паника | 91–128 |
| `CBMP::RemapLogo` / `remap_logo` | палитра-градиент `i/256` × (r,g,b) по 256 записям; ранний выход при `bitsPerPixel>8`; `reserved` не трогается | 130–147 |
| `GetBitmap`/`get_bitmap[_mut]` | весь буфер `&[u8]`/`&mut [u8]` (поле `data: Vec<u8>` приватно) | 149–152, 177 |
| `GetBitmapHdr`/`get_bitmap_hdr` | распарсенный заголовок-копия `bmp_t` (снапшот, не указатель — см. отклонения) | 154–157 |
| `GetTextureData`/`get_texture_data[_mut]` | `data[bitmapDataOffset..]` | 159–162 |
| `GetTextureDataSize`/`get_texture_data_size` | `bitmapDataSize` из заголовка | 164–167 |
| `GetPaletteData`/`get_palette_data[_mut]` | байтовый срез от `data+54` (записи по 4 байта b,g,r,reserved; длина — до конца буфера) | 169–173 |
| `BMP_T_SIZE=54` / `RGBQUAD_T_SIZE=4` | константы размеров packed-структур (адаптер, в C — `sizeof`) | 71, 172 |

Деструктор (строка 89, `if(data) delete[]data`) отдельным impl не нужен: буфер владеет `Vec<u8>`, освобождение — при drop; нулевого `data` после конструктора в оригинале не бывает.

## Сохранённые особенности оригинала (не чинить при склейке без решения)

- **`Increase`, строка 111**: `memset(newData+offset, 0, sizeof(bhdr.bitmapDataSize))` чистит только 4 байта (`sizeof(uint)`), а не `bitmapDataSize`. Баг перенесён как есть (в Rust буфер всё равно нулевой — см. ниже).
- **`RemapLogo`**: шаг градиента `i/256.0f` при `i<256` — последняя запись никогда не достигает полной яркости (255/256). Сохранено.
- **`colors`**: `(pixel_size==1)?256:0` при константном `pixel_size=4` всегда 0 — тернарка сохранена.
- Конструктор игнорирует входную неплотность: ширина всегда `(w+3)&~3` (68).

## Отклонения Rust (вынужденные, безопасные)

- Указатели → срезы/copy: `GetBitmapHdr` возвращает копию `bmp_t` (правка — через `get_bitmap_mut`); `GetPaletteData` возвращает `&[u8]`, не `&[rgbquad_t]` (packed-структуры нельзя ссылаться на поля, а срез байтов честно повторяет раскладку 4 байта/запись).
- Неинициализированная память C (`new byte[]` в `Increase`) → `vec![0; n]`: области, которые в C были мусором из-за бага строки 111, в Rust детерминированно нули.
- Арифметика размеров — `wrapping_*` (C `uint` заворачивается): переполнение на гигантских `w/h` в Rust даст тот же wrap-результат либо панику индексации среза вместо UB; в debug — без лишних паник переполнения.
- Срезы короче 54 байт / обрезанная текстура в `Increase`/`RemapLogo` → паника (bounds check) вместо UB.

## NEEDS

- ~~**`CBMP::LoadFile` (строка 57) — не реализован**~~ — **закрыто в
  REALIZATION PASS** (см. ниже): реальная реализация поверх `std::fs`,
  повторяющая `xash3d/mainui/Utils.cpp:384`. Интегратору при склейке
  останется только заменить `std::fs::read` на движковый `COM_LoadFile`,
  если понадобится VFS движка вместо диска.
- **dedup**: `byte`/`uint` — локальные алиасы, заменить общими из
  `xash3d_types.h`/`common.h` при склейке; `word` дублируется с
  `common/const.h:745`. INTEGRATOR: `pub type word/uint/byte` в lib.rs
  помечены комментариями `dedup:`.
- Потребители (для справки интегратору): `font/BaseFontBackend.cpp:85-207`
  (`GetTextureData`/`GetBitmapHdr()->fileSize` → `PIC_Load`),
  `menus/PlayerSetup.cpp:319,333` (`LoadFile` + `COM_SaveFile(GetBitmap(), fileSize)`).

## FIX PASS W3-B128 — E0793 (reference to packed struct field unaligned)

- Причина: `assert_eq!(hdr.<поле>, …)` в тестах берёт ссылку на поле
  `#[repr(C, packed(1))] bmp_t`; ссылка на не-выровненное поле — E0793 (UB).
  Прод-код полей по значению (`Copy`) не цеплял.
- Фикс (минимальный, только `src/lib.rs`): каждое проверяемое поле сначала
  копируется в локалку (`let width = hdr.width;` и т.д.), `assert_eq!`
  сравнивает локалки. Затронуто 19 мест E0793 в 3 тестах
  (`new_pads_width_and_fills_header` ×14, `new_exact_multiple_width_unchanged` ×1,
  `increase_copies_old_rows_to_end` ×4).
- Сопутствующе (без этого lib не собирался, `cargo test` не запускался):
  1×E0502 в `CBMP::GetTextureData` — `bitmapDataOffset` вынесен копией в
  `let off = …` до `&mut self.data[off..]`, иначе immutable-borrow от
  `get_bitmap_hdr()` конфликтует с mutable-borrow.
- Проверка: `cargo test` — GREEN, 9 passed / 0 failed / 0 ignored
  (+ 0 doc-tests). Менять API/поведение не потребовалось.

## REALIZATION PASS W3-B128 — CBMP::LoadFile

- До: 1 реальный `todo!()` (`CBMP::LoadFile`; второй, заявленный в брифе
  пасса, на диске не найден — остальные методы уже были настоящими:
  `new`/`Increase`/`RemapLogo`/аксессоры). Тесты: 9 passed.
- После: `todo!()` в `src/` — 0. `LoadFile(&CStr) -> Option<Self>`
  реализован поверх `std::fs::read` (на unix путь берётся из байтов
  `CStr` без потери не-UTF8; вне unix — `to_str()`), API не менялся.
- Семантика зеркалит `xash3d/mainui/Utils.cpp:384-411`:
  не читается (`COM_LoadFile` == NULL) → `None`; длина < 54 → `None`;
  сигнатура не `BM` → `None`; `width == 0 || height == 0` → `None`
  (проверки — через существующий `bmp_t::from_bytes`); иначе
  `CBMP::new(width, height)` + memcpy байтов файла в буфер
  (`COM_FreeFile` = drop байтов; утечка буфера на ветках отказа в C
  не воспроизводится).
- Безопасные отклонения от UB оригинала: файл длиннее аллокации
  `new CBMP(w,h)` (напр. 8-битный с палитрой у маленькой картинки) в C
  переполняет кучу через memcpy — здесь буфер дорастает до длины файла.
  Отрицательная `height` (top-down BMP) аллоцируется по модулю; заголовок
  затем перезаписывает memcpy байтами файла.
- Тесты (+2, итого 11): `load_file_roundtrip_from_disk` — файл из
  `CBMP::new`-буфера с заполненной текстурой roundtrip-ится целиком
  (и через `LoadFile`, и через `load_file`); 
  `load_file_rejects_missing_short_bad_magic_and_zero_dims` — missing /
  <54 байт / не-`BM` / zero width / zero height → `None`.
- Проверка: `cargo test` — GREEN, 11 passed / 0 failed / 0 ignored
  (+ 0 doc-tests), лог `/tmp/opencode/real-w3b128`, без warning'ов.

## MAINUI MENU (2026-12-19, аудит)

Аудит против `BMPUtils.h`: REAL всё (packed BMP header, increase/remap,
load_file поверх std::fs). Заглушек нет (бывший todo! в LoadFile закрыт).
Интегратор: заменить `std::fs::read` на движковый `COM_LoadFile` (W3-B135)
при нужде в VFS; dedup `word/u32/u8` с каноном.
Тесты: `11 passed; 0 failed; 0 ignored` (baseline).

