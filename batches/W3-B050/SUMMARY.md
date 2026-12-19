# W3-B050 (snd_wav.c) — FIX PASS

## Центральный баг
- `src/lib.rs:1552` (тест `memory_file_seek_semantics`):
  `f.seek(0x7zzz_friendly, SEEK_SET)` — невалидный суффикс `zzz_friendly`
  у числового литерала, компиляция падала (`invalid suffix`).

## Правка (основная)
- `0x7zzz_friendly` → `0x7fff_ffff_ffff_ffff` (`i64::MAX`).
- Семантика сохранена: тест проверял только seek с SEEK_SET на огромное
  смещение далеко за конец файла ⇒ успех (0). База при SEEK_SET равна 0,
  `wrapping_add` не переполняется, `pos = i64::MAX >= 0`.

## Попутные блокеры GREEN (только тесты, прод-код не тронут)
Выявлены при проверке после основной правки; без них `cargo test` не собирался/падал:

1. `src/lib.rs:1175` — E0308: `qboolean::from(TRUE)` имеет тип `qboolean`,
   сравнивался с `bool`. Заменено на `bool::from(TRUE)` (проверяется именно
   `impl From<qboolean> for bool`, вторая строка теста уже проверяла обратный From).
2. Тест `stream_find_next_chunk_walks_and_pads` — неверные ожидания против
   C-семантики (формула в докстринге `stream_find_next_chunk` и путь
   `stream_open_wav` на ней проходят):
   - после поиска `RIFF`: `last` 12 → 46 (`0 + 8 + pad(riff_len=38)`, riff_len
     охватывает `WAVE`+подчанки, т.е. конец файла);
   - перед поиском `fmt ` добавлен сброс `last = 12` — как в `stream_open_wav`
     (`iff_data_i = tell + 4` после чтения длины RIFF);
   - позиция после нахождения чанка: `tell()` 12 → 16 (после прочитанного id чанка).

## Проверка
- До правки: `cargo test` — compile error (invalid suffix + E0308 по п.1).
- После правок: `cargo test` в `batches/W3-B050` — **GREEN**:
  - unit-тесты: **18 passed, 0 failed, 0 ignored**;
  - doc-tests: 0.

## Счётчики
- Изменено файлов: 2 (`src/lib.rs`, `SUMMARY.md` — новый).
- Мест правок в `lib.rs`: 3 (строки 1175, 1425-1428, 1552); прод-код: 0 изменений.
- Тестов всего: 18, прошло: 18.
