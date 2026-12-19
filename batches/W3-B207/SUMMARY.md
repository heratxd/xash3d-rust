# W3-B207 — `xash3d/mainui/miniutl/fmtstr.h` → Rust (crate `w3_b207`)

## Файлы
- `Cargo.toml` — package `w3_b207`, edition 2021, zero deps.
- `src/lib.rs` — порт (905 строк с тестами).
- `SUMMARY.md` — этот файл.

## Что в оригинале
Обрезанный miniutl-вариант (160 строк): **только** макрос `FmtStrVSNPrintf`,
`QUIET_TRUNCATION` и класс `CNumStr` (буфер 28 байт). Полного Source-`CFmtStr<N>`
в этом файле нет — не выдумывать.

## API: done (66 distinct pub items, 0 stub)
- `CNumStr` (1 struct): `new`/`Default`, 13 `from_*` (explicit-конструкторы:
  bool, i8/u8, i16/u16, i32/u32, i64/u64, c_long/c_ulong, f64/f32),
  13 `set_*` (fast-digit путь `(utype)v < 10` дословно, включая знаковые
  отрицательные → медленный путь), акцессоры `as_str`/`string`/`access`/
  `buffer`/`length()->i32`/`len`/`is_empty`/`add_quotes`, 15 C-алиасов
  (`SetBool`…`AddQuotes`, `String`, `Access`, `Length`), assoc const `CAPACITY`.
  Трейты: `From<T>`×11, `Display`, `AsRef<str>`, ручной `Debug`, `Clone/Copy/Eq`.
- Константы: `QUIET_TRUNCATION` (`_DEBUG`→`cfg(debug_assertions)`,
  false в debug / true в release), `NUM_STR_BUF_SIZE = 28`.
- `%.18g` для `SetDouble`/`SetFloat` — реальная эмуляция C (`{:.17e}` +
  перестановка точки: `%e` при `exp < -4 || exp >= 18`, иначе `%f`,
  хвостовые нули режутся; `+0.0`→`"0"`, `-0.0`→`"-0"`, `1.0`→`"1"`,
  inf/nan как glibc). Float промоутится в double, как в varargs.
- Макрос усечения: `fmt_str_vsnprintf!` (`#[macro_export]`, со своим
  `static AtomicI32`-аналогом `scAsserted`) + функциональная версия
  `fmt_str_vsnprintf(...)` с явным счётчиком.
- Локальные шиммы из `strtools.cpp:225-292` (реализованы, не стабы):
  `v_snprintf`, `v_vsnprintf_ret` — семантика «длина фактически
  записанного, при overflow `bufferLen-1` + NUL», помечены `LOCAL DEDUP`.
- 8 type-алиасов `int8/uint8/int16/uint16/int32/uint32/int64/uint64`,
  помечены `LOCAL DEDUP`.

## Stub / пропущено
- Стабов нет.
- Ветка `_WIN32` (`_itoa`/`_i64toa`) не портирована — значения тождественны
  портированной POSIX-ветке.
- `SetHexUint64` в C закомментирован (строка 134) — не портирован.
- C-поля `m_szBuf`/`m_nLength` (`protected`) → приватные поля + акцессоры.

## NEEDS (интегратору)
- Dedup: алиасы `int8..uint64` с `types.rs`; шиммы `v_snprintf`/
  `v_vsnprintf_ret` с портом strtools (сигнатуры расходятся: Rust берёт
  готовую строку `impl AsRef<str>` вместо `va_list`+format).
- `operator const char*` → `AsRef<str>`/`Display`/`as_str`, не `Deref`
  (конфликт с `len()`); если нужен `Deref` — осознанное решение интегратора.
- `From<c_long/c_ulong>` нет (на LP64 это i64/u64, конфликт) — есть
  `from_c_long/from_c_ulong/set_c_long/set_c_ulong` с дословной
  диспетчеризацией `sizeof==4`.
- `Assert` в макросе усечения: в C это безусловный `assert()` ⇒ при
  `quiet=false` умирает на первом усечении (инкремент `scAsserted`
  недостижим), при `NDEBUG` — no-op + инкремент. В Rust это
  `debug_assert!` (debug — panic, release — no-op + инкремент).
- `AddQuotes`: off-by-one оригинала при `len==26` (C пишет NUL за буфер)
  — в Rust NUL не пишется, содержимое по `len` то же, UB нет.
- `store()` зануляет хвост за NUL (в C — старый мусор, ненаблюдаемо
  через строковый API, видно только через `buffer()`/`access()`).

## Тесты (локально, PASS 1)
- `cargo test` (debug): **15 passed**; `--release`: **14 passed**
  (nonquiet-panic тест cfg-gated под debug). Target уводился в
  `/tmp/opencode/w3b207-target`, в батче только `Cargo.toml`/`Cargo.lock`/
  `src/lib.rs`/`SUMMARY.md`.
- Покрыто: fast/slow пути всех ширин + экстремумы, c_long, `%.18g`
  (0.1, 1e17/1e18 граница, 1e-5/0.0001, сабнормал 5e-324, ±inf, ±nan),
  float-промоушн (0.1f, 3.14f), `AddQuotes` (42, пустая, len=26, panic на 27),
  шиммы усечения (ровно влезло ≠ усечение), макрос, `QUIET_TRUNCATION`.
