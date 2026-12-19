# W3-B095 — loader/registry.c + registry.h

Порт: `/home/heratxd/dev/xash3drust/xash3d/loader/registry.c` (532 строки) + `registry.h` (40 строк) → `w3_b095`, edition 2021, zero deps. PASS 1: только файлы, `cargo test` не запускался (центральный прогон оркестратора).

## API done (real, in-memory логика)

- `Registry<S: RegistryStorage>`: плоский список `RegEntry { value_type, name, value }` + таблица хэндлов `HashMap<HKey, String>`; ленивая init при каждом вызове (`ensure_init`), корни `HKLM`/`HKCU` (`DIR=-25`), `generate_handle` от 249 (первый 250, пропуск корневых), `build_keyname` (`handle + "\" + subkey`, `None` → `"<default>"`, точные сравнения без нормализации).
- Методы по C-функциям: `reg_open_key_ex` (всегда новый хэндл, открытие несуществующего ключа успешно — квирк), `reg_close_key` (всегда 0, корни/неизвестные — no-op), `reg_create_key_ex` (DIR-запись со значением 45708 LE + `Some(REG_CREATED_NEW_KEY)` только при создании), `reg_set_value_ex` (create-or-replace + save), `reg_query_value_ex` (CineForm-хаки Resolution=1000/PixelFormats=0xffff, `min(len,*count)` копия, `ERROR_MORE_DATA` с требуемой длиной в `*count`, `ERROR_FILE_NOT_FOUND`), `reg_enum_value_a` (`index<10`, запись по имени хэндла, квирк `*count` только при малом буфере), `reg_enum_key_ex` (безусловный `ERROR_NO_MORE_ITEMS` — как в C), `free_registry` (сброс + lazy reinit из хранилища, счётчик хэндлов не сбрасывается).
- Формат файла (native LE: `i32 count` + per-entry `i32 type, u32 name_len, name, i32 value_len, value`): `encode_registry`/`decode_registry` настоящие; decode толерантен к усечённому хвосту (неполная запись отбрасывается).
- `MemoryRegistryStorage` — реальный in-memory бэкенд трейта (тесты + дефолт глобалки).
- extern "C" обёртки с точными C-именами поверх глобального состояния (`Mutex<Registry<MemoryRegistryStorage>>`, lazy init): `free_registry`, `RegOpenKeyExA`, `RegCloseKey`, `RegQueryValueExA`, `RegCreateKeyExA`, `RegSetValueExA`, `RegEnumValueA`, `RegEnumKeyExA`. Плюс `set_regpathname`/`regpathname_global`.
- Типы (dedup, помечены `integrator: dedup`): `Long`/`c_long`, `HKey`, `RegValueType`, `FileTime`; константы: `HKEY_CURRENT_USER=0x80000001`, `HKEY_LOCAL_MACHINE=0x80000002`, `DIR=-25`, `ERROR_SUCCESS/FILE_NOT_FOUND(2)/MORE_DATA(234)/NO_MORE_ITEMS(259)`, `REG_DWORD=4`, `REG_CREATED_NEW_KEY=1`, `REG_OPENED_EXISTING_KEY=2`, `DEFAULT_REG_PATH="/mnt/data/xash/registry/"`, `DEFAULT_VALUE_NAME="<default>"`, CineForm-пути/значения, `ENUM_VALUE_MAX_INDEX=10`.
- Тесты (18, в `src/lib.rs`): корни/init, create+status+DIR-magic, open-nonexistent квирк, set/query/replace, MORE_DATA+partial copy, missing/invalid handle (коды 2/1/-1), CineForm оба хака, `<default>` value, close roots/removal, enum value (index<10, count-квирк, малый буфер), enum key always 259, encode/decode roundtrip (бинарь с NUL) + truncated tail, persistence reload из байтов хранилища, free+lazy reinit, handle generation 250/251/252, константы заголовков, extern "C" roundtrip (open→set→query→enum→close→free).

## API stub (todo!(), needs файловая реализация)

- Трейт `RegistryStorage` — `todo!()`-дефолты: `read_all` (C: `open(localregpathname, O_RDONLY)`, `None` при отсутствии файла), `write_all` (C: `open(..., O_WRONLY|O_CREAT, 00666)` + write всего сериализованного реестра). `StubRegistryStorage` — пустая реализация на дефолтах (паникует при любом вызове — до подключения файлового бэкенда).

## NEEDS

- Интегратору: файловая реализация `RegistryStorage` (open/read/write файла реестра, std::fs), затем глобальное C-состояние заменить на файловый бэкенд либо собирать `Registry<FileStorage>` у вызывающего; путь по умолчанию в C захардкожен (`/mnt/data/xash/registry/`) и `init_registry` безусловно перезаписывает `regpathname` — preset игнорируется (квирк сохранён, помечен в коде).
- Dedup-кандидаты (помечены `integrator: dedup`): `Long`/`HKey`/`RegValueType`/`FileTime` → типы мейн-крейта (libc/winapi-слой); `ERROR_*`/`REG_*`/`HKEY_*` константы → общий wine-слой.
- Отклонения от C-UB (задокументированы в коде): `count=NULL` в Query/Enum трактуется как ёмкость 0 (C разыменовывает `*count` безусловно); `newkey/status=NULL` пропускают запись; не-UTF8 C-строки — lossy; decode оборванного файла отбрасывает неполную запись (в C — недоинициализированная память). Поведение на валидных входах совпадает с оригиналом, включая сохранение `save_registry()` после каждой мутации (через бэкенд).

## FIX PASS (W3-B095)

- E0503 `RegEnumValueA`: `cap` для `data_slice` теперь вычисляется до создания `&mut`-заимствований `type_tmp`/`count_tmp` (значение то же — `max(*count,0)`), семантика не изменена.
- Заодно E0382 `RegQueryValueExA` (тот же лог): `match count_out` → `match &count_out`, чтобы `count_out` не move-ился при чтении ёмкости и остался доступен замыканию `with_global`.
- Проверка: `cargo test` GREEN — 18 passed, 0 failed, 0 ignored (doc-tests 0). Остались только предсуществующие warning-и `unused_mut`.

## REALIZATION (W3-B095)

- Before: трейт `RegistryStorage` с `todo!()`-дефолтами (2 макроса), `StubRegistryStorage` паниковал при любом реальном вызове; файлового бэкенда не было (18 тестов, `cargo test` GREEN только на in-memory/Memory).
- After: `todo!()` в `src/lib.rs` — 0 (все упоминания убраны из кода и доков).
  - Дефолты трейта нейтральные, без паник: `read_all → None` (как `fd == -1`: `create_registry` с корней), `write_all → no-op`. `StubRegistryStorage` — пустая реализация на дефолтах: старт с корней, мутации работают in-memory, после `free_registry`+reinit значение потеряно.
  - Новый реальный `FileRegistryStorage` (+ алиас `FileStorage`): `read_all = std::fs::read(path).ok()`, `write_all = std::fs::write` (создание 0666-umask, перезапись с усечением; родители создаются `create_dir_all` — в C там был `printf`-only отказ; ошибка записи молча игнорируется как в C). Путь: конструкторы `new`/`with_path`, `path()`, дефолт — буквальный C-путь [`DEFAULT_REG_PATH`] = `/mnt/data/xash/registry/` (`localregpathname` из `init_registry`); для IO завершающий `/` срезается (`effective_path`), иначе `fs::write` по этому пути не создал бы обычный файл.
  - Сериализация не дублируется: `Registry::load_or_create`/`write_storage` по-прежнему ходят через существующий настоящий кодек `decode_registry`/`encode_registry`; файловый бэкенд двигает только байты.
  - Добавлены удобные конструкторы `Registry::new_file(path)` / `Registry::new_file_default()` (аддитивно, API не менялся). Глобальное extern "C"-состояние оставлено на `MemoryRegistryStorage` (иначе тест про потерю значения после `free_registry` ломался бы); вызывающий собирает `Registry<FileRegistryStorage>` сам через `Registry::init`/`new_file`.
  - Тесты: +3 (21 total): stub-нейтральность без паник и потеря значения после free; файловый roundtrip (missing → `None`, `fs::read` на диске == `encode_registry`, truncate перезаписью, новый экземпляр по тому же пути читает значение); автосоздание файла+родителей при отсутствии и молчаливая неудача записи на незаписываемом пути. Плюс сняли два `unused_mut` warning (в `init` сигнатуре и в одном тесте) — сборка без warning-ов.
- Проверка: `cargo test` GREEN — 21 passed, 0 failed, 0 ignored (doc-tests 0), вывод в `/tmp/opencode/real-w3b095`.
