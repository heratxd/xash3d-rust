# W3-B061

PASS 1 порт. Центральный cargo test: PASS (17 passed, 0 failed) — BATCH_TEST_REPORT2.md.

Порт `soundlib/libmpg/libmpg.{c,h}` (134 + 55 строк) — тонкая glue-обёртка над ядром libmpg123 (`mpg123_handle_t`): создание декодера с флагами, feed/open заголовка, feed/read потоковая декодировка, tell/seek, закрытие.  PASS 1: вся glue-логика (порядок вызовов, маппинг кодов в `MP3_*`, проверки возвратов, хак `rdat.filelen` перед `get_songlen`, `p

## API
- pub fn: 12 — backend, backend_mut, close_decoder, create_decoder, feed_mpeg_header, feed_mpeg_stream, get_error, get_stream_pos, into_backend, open_mpeg_stream, read_mpeg_stream, set_stream_pos (+ `DriverCore::{new,backend,backend_mut,handle}` в REALIZATION)
- pub типов: 6 — Decoder, Mpg123Core, PfRead, PfSeek, TodoBackend, WavInfo (+ DriverCore)
- pub const: 17
- todo-стабов в коде: 2 (на диске фактически 18 тел в TodoBackend — см. REALIZATION)

## REALIZATION (W3-B061)

- **Before:** 18 тел `todo-стабов` в `TodoBackend impl Mpg123Core` (+ should_panic-тест на него; строка SUMMARY «2» не соответствовала диску). 17/17 тестов.
- **After:** `todo`-стабов в коде: **0**. API и glue-функции не менялись.
- **Wiring (path dep `w3_b063 = ../W3-B063`):** новый `DriverCore<B: w3_b063::Mpg123Backend>` — `Mpg123Core` поверх драйвера B063: хранит `w3_b063::Mpg123Handle`, делегирует `mpg123_init/exit/new/delete/param/open_feed/decode/getformat/replace_reader_handle/open_handle/read/tell/seek/plain_strerror` в free-fn `w3_b063::mpg123_*` (константы крейтов равны — тест `driver_consts_match_b063`; reader `PfRead` перетрансмятится в `RReadHandleFn`, `c_long` vs `isize` — на LP64 одна ABI). Вызовы без хэндла → нейтральные `MPG123_ERR`/`-1`/`MPG123_BAD_HANDLE`, как NULL в C.
- **Не совпало → нейтральный шов:** `mpg123_format_none`/`mpg123_format` у B063 отсутствуют (format.c — W3-B055 со своим `Mpg123Handle`) → `MPG123_ERR` (glue возвраты там игнорит); `get_songlen` — parse.c (W3-B064, свой хэндл) → `0` (семантика B064 без файла). Тот же нейтральный набор у `TodoBackend` вместо паник: коды → `MPG123_ERR`, `new` → `false`+`*error=MPG123_ERR`, `tell/seek` → `-1`, `get_songlen` → `0`, void → no-op, `done` обнуляется; `plain_strerror` обеих реализаций делегирует в таблицу `w3_b063` (совпадение 1:1).
- **Тесты:** 17 → **20 passed, 0 failed** (`CARGO_TARGET_DIR=/tmp/opencode/real-w3b061/target`, логи `before.log`/`after.log` там же). should_panic-тест заменён на `neutral_backend_seam_returns_err`; добавлены `driver_consts_match_b063`, `driver_core_no_handle_is_neutral`, `driver_core_lifecycle_decode_need_more` (glue `feed_mpeg_stream` сквозь реальный драйвер B063 с фейк-бэкендом `read_frame → NEED_MORE` даёт `MP3_NEED_MORE`, `get_error` → строка OK).
- **Честное ограничение:** настоящий PCM-декод не доказан — `DriverCore` generic над `w3_b063::Mpg123Backend`, его реальную реализацию поставляет интегратор (в тестах фейк). Во время пасса файл B063 параллельно правил соседний агент; проверка выше — против состояния на диске на момент финиша, плюс повторный прогон перед отчётом.

NEEDS: dedup локальных типов с остальными батчами при интеграции (помечены в коде); движковые зависимости — за трейтами.
