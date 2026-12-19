# W3-B213 — CUtlBuffer (utlbuffer.h 802 + utlbuffer.cpp 1900) → Rust, PASS 1

Пакет: `w3_b213`, ноль зависимостей, `src/lib.rs` — 3165 строк, 22 теста.

## Важная оговорка про авторство

PASS 1 открыл батч в состоянии «только Cargo.toml, пустой `src/`», начал
свой порт, но параллельно тот же батч писал другой агент (файл вырос до
3165 строк прямо во время работы). По правилу «lib.rs уже есть — не
переписывать вслепую» чужой порт **не переписывался**: проведена полная
верификация (сборка, тесты, покрытие API, clippy) и этот SUMMARY.
Сделано агентом-верификатором: проверка диска, `cargo test`, сверка
паблик-API с заголовком, обзор отклонений в шапке файла. Код не трогался.

## Проверка (факт, не отчёт)

- `cargo test` — **22/22 passed** (`binary_roundtrip_typed`,
  `text_roundtrip_typed`, `endian_flags`, `grow_and_seek`,
  `overflow_invalid_sticky`, `peek_and_get_line`, `cpp_comment_and_tokens`,
  `delimited_cstring_roundtrip`, `noesc_conversion`, `tabs_pretty_print`,
  `printf_and_scanf`, `convert_crlf_both_ways`, `external_and_readonly`,
  `external_growable_converts`, `swap_clear_purge_detach`,
  `get_up_to_and_fast_string`, `char_conversion_generic`,
  `ensure_capacity_exact_and_text_extra`, `copy_buffer_and_string`,
  `take_release_memory`, `growth_calc_matches_cpp`,
  `custom_overflow_hook`).
- `cargo clippy --lib` — только ворнинги на unsafe-обёртках
  (missing `# Safety` docs ×10, collapsible if, ручной case-insensitive
  compare, byte-str). Ошибок нет.
- Сверка имён с `utlbuffer.h`: все публичные методы C++ присутствуют
  (snake_case + CamelCase-обёртки). Отсутствуют как отдельные имена только
  protected-хелперы, приватные в Rust: `AddNullTermination` (есть
  `add_null_termination`), `CheckGet/CheckPeekGet/CheckArbitraryPeekGet`
  (snake_case есть), `OnPutOverflow/OnGetOverflow` (snake_case есть),
  `WasLastCharacterCR`, `PutTabs`, `GetDelimitedCharInternal`,
  `PutDelimitedCharInternal` — все есть приватно. `PeekStringMatch` —
  инлайн (см. ниже).

## Что портировано (done)

| Блок | Статус |
|---|---|
| `CUtlCharConversion` (ctor, escape/delimiter/length, conversion string/length, max length) | done |
| `CUtlCStringConversion` (reverse-map по 1-му байту), `CUtlNoEscConversion` | done |
| `GetCStringCharConversion` / `GetNoEscCharConversion` (+ владеющие копии) | done |
| `CUtlBuffer` оба конструктора + `from_buffer_copy`/`from_external_buffer`/`from_read_only_buffer` (unsafe вариант с реальным алиасингом) | done |
| Флаги, `SetBufferType`, `EnsureCapacity`, `SetExternalBuffer`, `SetReadOnlyBuffer`, `Clear`, `Purge`, `Swap`, `TakeOwnershipOfMemory`, `ReleaseToMemory`, `DetachAndClear`, `CopyBuffer` ×2 | done |
| Числовой I/O binary+text: char/u8/i16/u16/i32/u32/i64/u64/f32/f64, GetIntHex, endian-флаги | done |
| Строки: GetString, GetLine, GetStringFast, GetDelimitedString/Char, PeekStringLength, PeekDelimitedStringLength | done |
| EatWhiteSpace(+NoOverflow), EatCPPComment, ParseToken, GetToken | done |
| PutString(+WithoutNull), PutDelimitedString/Char, табы (Push/Pop/Enable, WasLastCharacterCR, PutTabs) | done |
| Printf/VaPrintf (шаблон 2047 байт как `temp[2048]`), Scanf/VaScanf | done* |
| PeekGet/PeekPut/ReservePut, SeekGet/SeekPut, Tell*, GetBytesRemaining, Base/String/CopyToString, Size/SizeAllocated, IsText/IsGrowable/IsExternallyAllocated/IsValid/ContainsCRLF/IsReadOnly | done |
| ConvertCRLF обеими направлями, SecureZero | done |
| Внутренний `CUtlMemory<uint8>`-стенд-ин `UtlMemoryU8` с точным `UtlMemory_CalcNewAllocationCount` (fixed-step и doubling cap 256 МиБ, старт 32 байта) | done (NEEDS: заменить настоящим CUtlMemory при появлении соседнего батча) |
| Overflow-хуки (boxed closures, `None` = дефолт C++) | done |
| Тесты | 22 |

## Отклонения / стабы (честно)

1. **Printf**: C `%d`-формат не поддерживается; вместо этого
   `fmt::Arguments` с Rust `{}`. Обрезка 2047 байт сохранена.
2. **Scanf**: вместо `va_list` — `&mut [ScanTarget]`; `%c%i%d%x%u%f%s`
   как в C + добавлены отсутствовавшие в C `%lld/%llu` (в оригинале они
   падали в `default: Assert(0)` — то есть текстовые
   `GetInt64/GetUnsignedInt64` в C++ возвращали мусор; здесь работают).
3. **Текст-float**: C `CNumStr` печатает `%.18g` (`0.1` →
   `0.10000000000000001...`); Rust `Display` — shortest round-trip.
   Значение round-trip'ится то же, байты текста отличаются.
4. **Базовый `FindConversion`**: C делает `V_strcmp` по всей строке
   (некорректно для потокового peek); Rust — корректный префиксный матч.
   CString-вариант повторяет C-таблицу байт-в-байт.
5. **`PeekStringMatch`** свёрнут в инлайн-проверки (нет отдельного метода).
6. **Вне-аллокационные peek** возвращают `None`/0 вместо разыменования
   непроверенного указателя (в C это UB-окно между SeekPut за границу
   и следующим Put; здесь рост ленивый на следующем put).
7. **`DetachAndClear`** возвращает `*mut u8`: owned-память течёт boxed
   slice'ом, external — исходный указатель; reclaim — по длине
   `size_allocated()` до detach, как в C.
8. **`GetStringFast`** → `Option<&str>` (в C — сырой указатель в буфер).
9. **Text `GetFloat`**: в C `Scanf("%f")` пишет в `float`, здесь парсинг
   идёт через f64 с кастом к f32 — для обычных значений эквивалентно.
10. Макросы `BEGIN/END_CHAR_CONVERSION` → `utl_char_conversion!` +
    конструкторы `new`/`c_string_conversion`/`no_esc_conversion`.

Стабов в смысле `todo!()/unimplemented!()/panic!` по стабам в коде нет
(проверено grep'ом); не реализованного публичного API из заголовка нет.

## NEEDS (на стыке батчей)

- `UtlMemoryU8` — заменить реальным `CUtlMemory<uint8>` when его батч ляжет.
- `CUtlString` — `copy_to_string(&mut String)`; при появлении CUtlString
  добавить typed-вариант.
- `CNumStr` — если нужен байт-в-байт `%.18g`, нужен отдельный порт fmtstr.h.
