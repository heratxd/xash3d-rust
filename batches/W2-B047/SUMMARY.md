# W2-B047 — hpak.c → Rust (PASS 1)

Источник: `xash3d/engine/common/hpak.c` (898 строк) + `filesystem.h:126-156`, `custom.h:26-72`.
Крейт: `w2_b047`, edition 2021, ZERO deps, всё в `src/lib.rs`.

## Формат (байты как в C)

- `hpak_header_t` 12 B LE: `ident='HPAK'` (`IDCUSTOMHEADER`), `version=1`, `seek` → директория.
- Директория: `count i32` + `count × hpak_dir_t`. Лампы лежат между хидером и директорией.
- `hpak_dir_t` = `resource_t` + `seek i32` + `size i32`. Поля resource_t: `szFileName[64]`, `type/nIndex/nDownloadSize i32`, `ucFlags u8`, `rgucMD5_hash[16]`, `playernum u8`, `rguc_reserved[32]` (префикс 126 B), далее 2 слота указателей pNext/pPrev. Пишем 64-бит раскладку `sizeof=152` (seek@144, указатели — нули, как текущий C-билд на x86_64), читаем автоопределением 152 либо legacy-32 `144` (seek@136) по размеру директории в файле.

## Сделано (REAL)

- Типы `[dedup]`: `Resource`, `HpakHeader`, `HpakDir`, `HpakContainer`, `QueuedLump` (hpak_t), константы, `type_from_index` (включая сохранённый баг C: `t_sound→"decal"`).
- MD5 с нуля (RFC 1321, инкрементальный) — нужен везде, не стаб.
- Парсинг: `parse_hpak`/`ParsedHpak` (хидер, count 1..=65535, авто-детект размера записи), `lump_data` с проверкой границ, `find_resource`, `resource_for_hash/index` (1-based), `get_data_bytes`.
- Сериализация: `build_hpak`, `create_pak_bytes`, `create_pak_from_stream` (с откатом позиции, как C), `add_lump_bytes`, `remove_lump_bytes`.
- Валидация: `validate_detailed` (пер-ламп отчёт) + `validate_hpak(bytes, quiet)` с семантикой C (quiet: первая плохая контрольная сумма = ошибка; non-quiet: всё ещё `Ok(true)`). Границы: AddLump 1024..=131072, Validate 1..=131071.
- FS через трейт `[dedup]`: `PakFileSystem` (+ `MemoryFs`), `ByteStream` (`SliceStream`/`VecStream`), `file_copy` чанками по 4096 (`MAX_SYSPATH`), `strip_extension`/`pak_name` (`.hpk`/`.hp2`).
- Хост-состояние C-глобалок в `HpakHost`: очередь (`add_to_queue[_from_stream]`, `flush_host_queue` newest-first), `hpk_maxsize`, `add_lump_to_fs`, `validate_pak_fs`, `check_integrity`, `check_size` (×1_000_000), lookups очередь→файл, `remove_lump_fs` (через `.hp2`, 1-ламп пак удаляется целиком), `validate_f` (`hpkval`), таблица команд `HPAK_Init`.

## Стабы

- `list_f` / `extract_f` / `remove_f` — в C пустые `// TODO: implement`, здесь no-op с тем же статусом. Компрессии в hpak.c нет — `todo!()` не понадобился.

## Отклонения от C (там память битая — воспроизводить нельзя)

1. `HPAK_AddLump`: `Q_memcpy(hpak2.dirs, hpak1.dirs, hpak1.count)` копирует count *байт*; новая запись пишется в `hpak1`, а не в `hpak2`; count не инкрементируется; дубликат находит ресурс и проваливается в use-after-free. Здесь: сортированная вставка по MD5 (upper bound — задумка C), count+1, `Err(Duplicate)`.
2. `HPAK_RemoveLump:838`: `hpak_read.dirs[j].seek` вместо `[i]` — копировалась чужая лампа. Здесь правильный индекс.
3. `HPAK_CreatePak` при плохой сумме оставляет полузаписанный файл открытым — здесь просто `Err`, байтов нет.
4. `HPAK_ResourceForIndex` при отсутствующем файле дерефит NULL, `GetDataPointer` в файловой ветке не выставляет `*size` — здесь `Ok(None)` / длина из данных.
5. `HPAK_AddLump` не проверяет ident (только version) — здесь строгий парсер проверяет оба; пустой файл/нет файла в FS-валидации = `Ok(true)` сохранено.

## NEEDS (для интегратора)

- `[dedup]` слить `Resource`/hpak-типы с центральными (`custom.h`/`filesystem.h` порты), трейт `PakFileSystem`/`ByteStream` — с центральным FS-слоем. Не делать второй MD5, если центральный уже есть — свериться.
- Подтвердить размер записи по живому 32-битному `custom.hpk` (есть ли файлы именно 144 B/entry); если подтвердится 152-only — убрать legacy-ветку.
- Команды `hpklist/hpkextract/hpkremove` реализовать при необходимости (в C TODO). Привязать `hpk_maxsize` к центральному cvar, `MsgDev`-логи — к центральному логгеру.
- Глобальная `hpak_queue` → владелец `HpakHost` (синглтон/стейт движка).

## Тесты (в `src/lib.rs`, cargo test)

MD5 RFC-векторы + инкремент; hand-built hpak байты вручную (152 и 144) → парсинг/lookup/валидация; порча байта/магии/версии; create roundtrip + bad checksum + стрип-позиция; add sorted/duplicate/.bounds; remove + OnlyOneLump; validate size>131071; type mapping; pak_name; file_copy; host: очередь→flush→ MemoryFs, add/remove через `.hp2`, check_size, hpkval argc; truncated/bad count.

## Fix pass (центральный лог: could not compile, 2 ошибки lib / 3 test)

- E0277 `Default` для `[u8; 64]` в `Resource`: `Default` убран из derive, ручной `impl Default` с нулевыми полями (`src/lib.rs:159-172`) — семантика та же, что дала бы derive.
- E0308 в тесте (`copy_from_slice(b"decals\0\0"[..8])` без `&`): в текущем `hand_built` копирование через переменные/`&`-ссылки (`src/lib.rs:1232-1239`); строка из лога в дереве отсутствует.
- E0106 из центрального хвоста в текущем дереве не воспроизводится (сборка без ошибок и предупреждений).
- Дополнительных правок кода не потребовалось: фиксы в дереве уже на месте (mtime `src/lib.rs` позже центрального прогона).

Проверка: чистая сборка (`CARGO_TARGET_DIR=/tmp/opencode/w2b047-verify2 cargo test`) — **16 passed; 0 failed; 0 ignored**, doc-tests 0. Штатный `cargo test` в крейте — также GREEN.
