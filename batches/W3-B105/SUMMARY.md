# W3-B105 — xash3d/loader/wine/ldt.h

Порт одного заголовка (92 строки, копия Wine LDT из MPlayer) в Rust, без зависимостей.
Потребителей в дереве у заголовка нет: все символы встречаются только в нём самом.

## API

Типы:
- `seg_type` — `#[repr(C)]`-enum: `SEGMENT_DATA=0`, `SEGMENT_STACK=1`, `SEGMENT_CODE=2`, `Default = SEGMENT_DATA`.
- `ldt_entry` — `#[repr(C)]`: `base, limit: c_ulong`, `seg_32bit, read_only, limit_in_pages: c_int`, `r#type: seg_type` (поле `type` в C → raw-идентификатор `r#type` в Rust).
- `ldt_copy_entry` — `#[repr(C)]`: `base, limit: c_ulong`.
- DEDUP (`windef.h`, в `ldt.h` только подключается): `WORD=c_ushort`, `DWORD=c_ulong`, `LONG=c_long`, `SEGPTR=DWORD` + хелперы `loword/hiword/makelong/selectorof/offsetof` (та же обрезка до WORD, что в макросах C).

Константы: `LDT_SIZE=8192`, `AHSHIFT=3`, `AHINCR=8`, `FIRST_LDT_ENTRY_TO_ALLOC=17`, `W32S_OFFSET=0x10000`, `LDT_FLAGS_TYPE=0x03`, `LDT_FLAGS_READONLY=LDT_FLAGS_EXECONLY=0x04`, `LDT_FLAGS_32BIT=0x08`, `LDT_FLAGS_BIG=0x10`, `LDT_FLAGS_ALLOCATED=0x80`.

Функции (C-макросы → `const fn`/fn, исходные имена также как `#[macro_export]`-макросы):
- Чистые: `selector_to_entry` (маска 0xffff до сдвига → 0..8191), `entry_to_selector`, `is_selector_system`, `ptr_seg_off_to_segptr`, `ptr_seg_off_to_hugeptr`, `w32s_app2wine`, `w32s_wine2app`, `w32s_application_from_flags`.
- Над срезами (`*_in`): `is_ldt_entry_free_in`, `is_selector_free_in`, `get_sel_base_in`, `get_sel_limit_in`, `get_sel_flags_in`, `ptr_seg_off_to_lin_in`, `ptr_seg_to_lin_in`, `is_selector_32bit_in` (короткое замыкание `||` как в C: системный селектор flags не читает).
- Unsafe-обёртки над глобалами: те же имена без `_in` (`get_sel_base`, `ptr_seg_to_lin`, …) + `w32s_application`.

Extern-объявления (определений в дереве нет): `LDT_BytesToEntry`, `LDT_EntryToBytes`, `LDT_GetEntry`, `LDT_SetEntry`, `LDT_Print`, статики `ldt_copy`, `ldt_flags_copy`.

## NEEDS

- Реализаций `LDT_*` и данных `ldt_copy`/`ldt_flags_copy` в дереве нет (только заголовок, `ldt.c` отсутствует): при реальном использовании нужна линковка с оригинальным Wine-объектом; крейт самодостаточен как библиотека объявлений и чистых хелперов.
- `PROCESS_Current()` / `PDB32_WIN32S_PROC` / struct с полем `flags` (Wine `process.h`/`psp.h`) в дереве отсутствуют. Значение маски не выдумывалось: `PDB32_WIN32S_PROC` объявлена extern-статикой-заглушкой (в C это `#define`, символа нет — с оригиналом не слинкуется), `PROCESS` — стаб только с полем `flags` (layout настоящего не утверждается). Точный порт `W32S_APPLICATION()` требует настоящих заголовков; чистое ядро — `w32s_application_from_flags(flags, mask)`.
- DEDUP-типы/макросы из `windef.h` (`WORD/DWORD/LONG/SEGPTR`, `LOWORD/HIWORD/MAKELONG/SELECTOROF/OFFSETOF`) определены локально; при слиянии с батчем windef.h заменить дубли на импорт.
- `unsigned long` → `c_ulong`: на LP64 Linux x86_64 размер 8 байт (как в C); на 32-битной цели layout `ldt_entry`/`DWORD` изменится так же, как в оригинале.
- Тесты (PASS 1): файлы только записаны, `cargo test` не запускался — проверка на стороне оркестратора.
