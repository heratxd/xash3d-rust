# W2-B048 — identification.c → Rust

Портирован один файл: `xash3d/engine/common/identification.c` (723 строки) → standalone crate `w2_b048` (edition 2021, ноль зависимостей, только `batches/W2-B048/`).

Примечание: описание батча («detect game dirs by files/signatures, gameinfo parsing») не соответствует реальному файлу — в оригинале unique-id генерация (bloom-filter по серийникам железа, XOR-маски `.xash_id`, MD5). Портирована фактическая логика файла.

## API count: 76 публичных элементов

- 19 `pub const`: `BF64_MASK`, `MAXBITS_GEN=30`, `MAXBITS_CHECK=36`, `SYSTEM_XOR_MASK=0x10331c2dce4c91db`, `GAME_XOR_MASK=0x7ffc48fbac1711f1`, `MAX_STRING=256`, лимиты чтения `BLOOM_MAX_SIZE=512` / `SERIAL_FILE_READ_LEN=255` / `CPUINFO_READ_LEN=1023`, имена команд `CMD_BLOOMFILTER|VERIFYHEX|TESTCPUINFO`, пути `PROC_CPUINFO_PATH`, `SYS_CLASS_NET_PREFIX`, `SYS_BLOCK_PREFIX`, `BLOCK_CID_POSTFIX=device/cid`, `NET_ADDRESS_POSTFIX=address`, `WMIC_PHYSICALMEDIA_CMD`, `WMIC_BIOS_CMD`.
- 6 типов: `BloomFilter` (алиас u64), trait `IdFs`, `StdFs` (реальный `std::fs`), `MemFs` (HashMap, для тестов/встраивания), `RawIdSources`, `Identification` (состояние трёх статиков `id`/`id_md5`/`id_customid`).
- 33 свободные функции: `crc32_raw` + 7 bloom (`bloom_filter_process[_sized|_str]`, `weight`, `contains_string`, `from_args`, `command_output`) + `verify_hex[_bytes]`, `verify_hex_command_output` + сбор серийников (`process_file`, `process_cpu_info[_at]`, `validate_net_device`, `process/check_net_devices`, `process/check_files`, `atoi_bytes`) + WMIC-текст (`process/check_wmic_text`) + генерация/проверка (`generate_raw_id[_with_sources]`, `check_raw_id[_with_sources]`, `check_id_value[_with_sources]`) + `parse_hex_id`/`format_hex_id` + MD5 (`md5_digest`, `md5_hex`, `md5_hex_of_id`).
- 18 методов: `IdFs::{exists,read_bytes,list_dir,write_bytes}` (4), `MemFs::{new,insert_file,insert_dir}` (3), `Identification::{new,raw_id,id,id_md5,custom_id,get_md5,set_custom_client_id,check,check_with_sources,init_linux,init_linux_with_sources}` (11).

## Реализовано по-настоящему (не стабы)

- Bloom-filter: CRC32 raw без final XOR (init `0xFFFFFFFF`, таблица из crclib.c), чанки по 6 бит, отсечка `size==0 || >512`, `ProcessStr` останавливается на NUL, weight = popcount, contains как в C (включая `(f&0)==0 → true`).
- `ID_VerifyHEX` целиком, включая баг `while(*hex++)`+чтение `*hex`: первый символ не рассматривается (в тестах: `"9af"→false`, `"19af"→true`).
- Сбор по FS через `IdFs`: `ID_ProcessFile` (255 байт), `ID_ProcessCPUInfo` (1023 байт, `Serial`+6 до `\n`), `ID_ProcessFiles`/`ID_CheckFiles` с отсечкой по `MAXBITS_GEN`, подсчёт subset-совпадений.
- `ID_GenerateRawId`/`ID_CheckRawId` композиции Linux (CPU → `/sys/block/*/device/cid` → net; проверка в обратном порядке net/files/CPU) + `ID_Check`: вес > 36 → 0, иначе нужно `weight>>2` (мин. 1) совпадений.
- Полный MD5 (Init/Update/Final/Transform из crclib.c, 64 шага) — векторы RFC в тестах; `id_md5` = hex MD5 от 8 LE-байт raw id.
- Персистентность `ID_Init` (не-Windows/Android ветка): чтение `$HOME/.config/.xash_id` → `$HOME/.local/.xash_id` → `$HOME/.xash_id` (первый читаемый, без перебора при непарсящемся файле), XOR `SYSTEM_XOR_MASK` + check; иначе игровой `.xash_id` с `GAME_XOR_MASK` + check; иначе генерация; запись system (первый writable из трёх путей) и game файла в `%016llX`. `parse_hex_id` эмулирует `sscanf("%016llX")` (ширина 16 со знаком/`0x`).
- `ID_SetCustomClientID`/`ID_GetMD5`: None = no-op, обрезка до 255 символов, кастом перекрывает MD5.

## NEEDS / стабы / сохранённые баги оригинала

- **Баг оригинала, сохранён verbatim:** `ID_ValidateNetDevice` требует одновременного совпадения обоих префиксов `ccmni` (ширина 6 с NUL) и `ifb` (ширина 4 с NUL) через `||` — невозможно, поэтому всегда `false`, чтение `addr_assign_type` недостижимо, net-устройства никогда не попадают в raw id. Лечение требует решения upstream (вероятный фикс логики/оператора не применён).
- **Баг оригинала, сохранён:** `ID_VerifyHEX` пропускает первый символ (см. выше).
- Windows: реестр `ID_GetKeyData`/`ID_SetKeyData`, запуск WMIC `ID_RunWMIC` (пайпы/`CreateProcess`, кап 4096 байт) — не портированы; WMIC-текст подаётся через `RawIdSources.wmic_outputs`, токенизация — `split_whitespace` вместо `COM_ParseFile` (кавычки/эскейпы не C-точные), header-токен пропускается как в C.
- Android (`Android_GetAndroidID`/`LoadID`/`SaveID`), iOS (`IOS_GetUDID`), Haiku (`find_directory`) — стабы через `RawIdSources`/`home: Option<&str>`; `init_linux` покрывает только POSIX-ветку `ID_Init`.
- Регистрация консольных команд (`bloomfilter`, `verifyhex`, `testcpuinfo`) — стаб: есть константы имён и хелперы вывода, Cmd-системы в крейте нет.
- MD5 raw id считается от LE-байт (C хеширует native-endian память `&id`).
- `StdFs::write_bytes` не создаёт родителей (как `fopen("w")`) — иначе ломается перебор кандидатов в `ID_Init`.

## Проверка

FIX PASS (E0277): `StdFs::list_dir` возвращал `Vec<String>`, но использовал `?` на `read_dir(...).ok()?`. По C-семантике (`opendir` fail ≠ fatal, просто нет записей) заменено на `match`: ошибка чтения каталога → пустой `Vec`. После этого вскрылась вторая ошибка компиляции уже в тестах (E0061/E0308): тест-функция `verify_hex_command_output` затеняла одноимённую импортированную из `w2_b048::*` функцию — переименована в `verify_hex_command_output_good_bad`, логика не менялась.

`cargo test` — GREEN: 22 passed, 0 failed (0 unit, 22 integration в `tests/identification.rs`, 0 doc; в центральном прогоне изначально 0/0 из-за E0277 в lib). Тесты на фейковом `MemFs`: CRC/bloom границы и NUL-семантика, все кейсы `verify_hex` с багом первого символа, `process_file`/`process_cpu_info` (true/false/пустые/отсутствуют), always-false валидация net, `process/check_files`, generate/check композиции, отброс `check_id_value`, Android/iOS/WMIC sources, MD5-векторы (вкл. мультиблок), `parse/format_hex_id` + XOR roundtrip, `init_linux` генерация+персистентность+перечтение, чтение из игрового `.xash_id`, без HOME, custom-id семантика, `StdFs` на отсутствующих путях, `MemFs` exists/write.
