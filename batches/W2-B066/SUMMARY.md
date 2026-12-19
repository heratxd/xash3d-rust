# W2-B066 — sv_custom.c → Rust (PASS 1 + REALIZATION)

Источник: `xash3d/engine/server/sv_custom.c` (368 строк, 9 функций).
Крейт: `batches/W2-B066/`, пакет `w2_b066`, edition 2021, **zero deps**, `src/lib.rs`.

## REALIZATION (W2 pass)

Before: 13 вхождений маркера заглушек в `src/lib.rs` (11 в дефолтных методах трейтов + 2 в комментах).
After: **0** в `src/lib.rs` и в этом файле. API и старые тесты сохранены (сигнатуры трейтов не менялись, только тела дефолтов; всё новое — аддитивно).

Диск перед работой проверен: mtime `src/lib.rs`/`SUMMARY.md` — дек 12, признаков конкурентного писателя не было; правки только в `batches/W2-B066/`.

### Реальные тела / конкретные имплы

| Что | Где | Как устроено |
|---|---|---|
| MD5 (`MD5_HashFile`) | `md5_bytes()` | Полный RFC 1321 MD5 без зависимостей (паддинг, 64 раунда, LE-дайджест); проверен векторами RFC + `a`×56 (граница паддинга) + `a`×10⁶ |
| FS + HPAK (`FS_LoadFile`, `HPAK_GetDataPointer`) | `FsResourceSource` | `std::fs::read` под `root`; HPAK: нормализация имени (`strip ext` + `.hpk`), парсинг заголовка (`IDCUSTOM_HEADER`/`IDCUSTOM_VERSION`), seek→count (1..=65535), MD5-лукап по смещению 77 в записи, автоопределение размера записи 152 (64-бит) / 144 (32-бит), bounds-check seek/size; найденный пустой лумп = `Some(empty)` (C «found») |
| HPAK по байтам | `hpak_data_for_hash()` | Тот же парсер без FS — переиспользуется `FsResourceSource` и тестами |
| Consistency MD5 | `FsConsistencyOps` | `std::fs::read` под `root` + `md5_bytes`; нет файла → `[0; 16]` (C игнорирует возврат `MD5_HashFile`) |
| Битврайтер (`BF_Write*`) | `VecBitWriter` | LSB-first поток, зеркалит `net_buffer.c`: one-bit по `cur&7`, UBitLong LSB-first, SBitLong = payload `numbits-1` + sign последним (минус через `0x8000_0000+v`), `WriteLong=SBitLong(·,32)`, `WriteString` = `SBitLong((i8)b,8)` с завершающим NUL (байты как есть), `WriteBits` = байты слайса LSB-first. Растущий Vec, без overflow |
| Game hook | `NoopGameHooks` | Пустой импл трейта — нейтральный дефолт для `pfnPlayerCustomization` без game DLL |

### Нейтральные дефолты трейтов (вместо заглушек)

- `ResourceSource`: `load_file`/`hpak_get_data_pointer` → `None` (C-семантика «файла нет»).
- `GameHooks::player_customization` → no-op.
- `ConsistencyOps::hash_file` → `[0; 16]`; `studio_bounds` → `None` (вызывающий превращает в C-`Host_Error`, как раньше). Полный `Mod_StudioComputeBounds` (кости/анимации) принадлежит бэкенду mod_studio, а не FS-чтению, поэтому здесь честно оставлен нейтральный `None`.
- `BitWriter`: все методы → no-op (дроп).
- `CustomDecalOps`/`CStubCustomDecalOps` без изменений: в C это голые стабы (`0`/`NULL`), портированы как были.

Логика precache/customization-списков (`SV_CreateCustomization*`, `SV_ClearCustomizationList`, consistency transfer, `SV_SendResources`/`SV_SendConsistencyList`) в PASS 1 уже была реальной и сохранена как есть, включая задокументированные квирки C (`flags & RES_CUSTOM` против `FCUST_*`, HPAK-hit пропускает FS/decal-ветку, `playernum=-1 → 255`, окно декали 1024..=16384, LE-байты f32 в `rguc_reserved`).

## Что сделано в PASS 1 (REAL)

Все 7 работоспособных функций C портированы с сохранением логики и квирков оригинала:

| C | Rust | Примечание |
|---|------|-----------|
| `SV_CreateCustomization` | `sv_create_customization` | prepend в голову списка, out-params → `CreateResult{success,index,n_lumps}` |
| `SV_CreateCustomizationList` | `sv_create_customization_list` | дедуп по MD5 (16б), `flags=3`, `-1` player, перезапись `nUserData2=lump_count`, вызов game hook; варнинги → `CustomizationListReport` |
| `SV_ClearCustomizationList` | `sv_clear_customization_list` | drain списка; **C-баг не воспроизведён**: после цикла там `pCur->pNext=NULL` при `pCur==NULL` (null-deref) |
| `SV_FileInConsistencyList` | `sv_file_in_consistency_list` | линейный скан до NULL-терминатора, `Q_stricmp` → ASCII case-insensitive |
| `SV_TransferConsistencyInfo` | `sv_transfer_consistency_info` | префикс `sound/`, MD5, bounds в `rguc_reserved[0]/[1..13]/[13..25]` (LE f32); `Host_Error` → `Err(ConsistencyError::HostError)` (мутации до ошибки сохраняются, как в C) |
| `SV_SendConsistencyList` | `sv_send_consistency_list` | delta-индексы `i-lastIndex`, гейты `mp_consistency`/`num_consistency_resources`/`hltv_proxy` — явные параметры |
| `SV_SendResources` | `sv_send_resources` | `svc_customization=45`, spawncount, count, поля per-resource, MD5 только при `RES_CUSTOM`, reserved-блок только при ненулевом |

Типы (11, минимум под dedup с `custom.h`/`eiface.h`/`server.h`): `ResourceType`,
`ForceType` (дискриминанты сохранены), `Resource` (без pNext/pPrev — владение через Vec/slice),
`WadFileHandle`, `CacheWad`, `Customization`, `CustomizationList`, `ConsistencyEntry`, `CreateResult`,
`CustomizationListReport`, `ConsistencyError`. Константы: все `RES_*`, `FCUST_*`,
`SVC_CUSTOMIZATION=45`, `MAX_MODEL_BITS=11`, `RES_CHECK_CONSISTENCY=(1<<7)`.

## NEEDS (для интегратора/orchestrator)

1. Dedup-слияние `Resource`/`Customization`/`ConsistencyEntry` с центральными типами движка; решить судьбу `pNext/pPrev`.
2. Привязать `studio_bounds` к реальному `Mod_GetStudioBounds`/`Mod_StudioComputeBounds` (модуль mod_studio); `FsConsistencyOps` закрывает только FS+MD5 часть.
3. `pfnPlayerCustomization`: в C хук получает `&mut` узел; здесь `&Customization` после вставки — проверить, нужна ли мутабельность; реальный game-DLL импл подставляется вместо `NoopGameHooks`.
4. Обработка `ConsistencyError` вместо `Host_Error` (фатальный выход — на стороне вызывающего).
5. Подтвердить семантику `BF_WriteBits` (байты vs биты) в центральном BF; здесь — байтовый срез, как в вызовах с `sizeof` (в C `sizeof` передаётся как nBits — сохранённый квирк на уровне вызывающего кода).
6. `szFileName[64]`: в Rust `String` без усечения; `Q_stricmp` в C не чисто ASCII — проверить локаль.
7. Bounds в `rguc_reserved`: LE-байты f32 (на LE-хостах идентично C `memcpy`); для BE-хостов уточнить.
8. HPAK-очередь из `hpak.c` (`hpak_queue`, in-memory) в `FsResourceSource` не эмулируется — только чтение с диска; если интегратору нужна очередь, это отдельный хост из W2-B047.

## Проверка

`CARGO_TARGET_DIR=/tmp/opencode/real-w2b066 cargo test --offline` в `batches/W2-B066/`:
**27 passed, 0 failed** (23 из PASS 1 + 4 новых: MD5-вектора, `VecBitWriter` против `net_buffer.c`-семантики + интеграция `sv_send_resources`, нейтральные дефолты всех трейтов, FS-источник/HPAK/`FsConsistencyOps` end-to-end на временной директории). Центральный прогон — за orchestrator.
