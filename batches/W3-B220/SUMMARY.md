# W3-B220 — `utlstring.cpp` (545) + `utlstring.h` (685) → Rust PASS 1

Порт: `crate /home/heratxd/dev/xash3drust/batches/W3-B220/` (package `w3_b220`, ZERO deps, `src/lib.rs`, 1471 строка).

## Диск

- На входе в батче лежал только `Cargo.toml` (lib.rs отсутствовал) — порт написан с нуля, финальный REAL-порт.

## Что сделано

`CUtlString` — модель `Option<Vec<u8>>`, где `None` ≡ `m_pchString == NULL` (строка никогда не задавалась). `None` vs валидная пустая строка — различимые состояния (`IsValid()`), C-строковая часть — байты до первого `\0` (семантика `strlen`/`strcmp`), буфер может хранить невидимый хвост за внутренним `\0`.

Покрыто faithfully всё из пары:

- конструкторы: `new()` (NULL), `with_preallocated(n)` (валидный пустой буфер `n-1` нулей при `n>0`; `n==0` → NULL), `from_cstr`/`from_cstr_str` (через `SetValue`), `from_utl_string` (копирующий);
- доступ: `string()`/`get()` (никогда не пусто по контракту — NULL отдаёт `b""`), `access()`/`access_mut()` (сырой буфер с хвостом за `\0`), `detach_raw_ptr()`, `set_ptr()`;
- `is_valid()`, `is_empty()`, `length()`/`len()`;
- `set_value`/`set`/`set_value_str` (NULL/пустая/начинающаяся с `\0` → NULL!), `clear()`, `set_direct()` (внутренние `\0` сохраняются, `n==0` → NULL);
- `append()` (пустое/NULL — no-op), `append_len()` (в NULL-ветке — `SetDirect` независимо от первого байта; хвост существующей строки за её первым `\0` отрезается, т.к. `cbOld` считается через `strlen`), `append_char()`, `append_repeat()` (NULL-ветка выделяет буфер даже при нуле);
- `swap()`, `to_lower()`/`to_upper()` (ASCII по c-view части), `secure_zero()` (занулить на месте, буфер остаётся), `wipe()` (занулить + освободить);
- `truncate(n)` (`m_pchString[n]='\0'` только при `n < len`);
- `replace_char()`, `replace()`/`replace_caseless()`/`replace_internal` (непересекающиеся вхождения, `None`-замена ≡ `""`, успешная замена всегда оставляет валидный буфер — shortcut `nNewLength == 1` в C++);
- `index_of()` (пустая цель → 0, не найдено → -1), `b_starts_with`/`b_starts_with_caseless`, `b_ends_with`/`b_ends_with_caseless` (`None`-цель → true);
- `remove_whitespace()`, `trim_whitespace()` (семантика `V_StrTrim` из `strtools.cpp`), `trim_trailing_whitespace()` (оригинальный цикл зануления; возвращает новую длину);
- `append_hex()` (пустой вход — no-op, переполнение `k_cchMaxString` — no-op);
- `truncate_utf8_bytes`/`truncate_utf8_chars`/`truncate_utf8_internal` — дословно по `utlstring.cpp:447-545`, включая 5/6-байтные lead-паттерны и проверку continuation со сдвигом базы `pb + 1`; missing bytes за концом буфера читаются как 0 (в C++ это UB); кап по байтам в оригинале применяется к началу символа — символ может вывести длину за кап (закреплено тестом);
- операторы: `PartialEq`/`Eq`/`PartialOrd`/`Ord` (через `String()`, NULL == "" == валидная пустая), `PartialEq<&str>`, `PartialEq<Option<&str>>`, `AddAssign<&str>`/`AddAssign<Option<&[u8]>>`/`AddAssign<&CUtlString>`, `Clone` (важная C++-семантика: копирование валидной пустой строки даёт NULL!), `From<&str>`/`From<Option<&str>>`/`From<String>`/`From<&[u8]>`/`From<&CUtlString>`, `Display`, std-`Hash` (c-view из `String()`);
- `CDefCaselessUtlStringEquals`/`CDefCaselessUtlStringLess` (`call()` — `V_stricmp` ASCII; `with_int(_)`; `operator_not()` всегда false);
- `HashFunctorCUtlString`, `HashFunctorUtlStringCaseless`, свободная `hash_item()` → `HashString*` = MurmurHash3 x86_32, seed 1047 (реализация `MurmurHash3_32` в дереве исходников отсутствует — только декларация в `generichash.h:29`; взят канонический алгоритм, caseless-вариант подаёт байты в ASCII-lowercase; сверено независимой питон-реализацией: `""` → `0x15c71410`, `"hello"` → `0xd20033c8`);
- формат: `format_with(Arguments)`/`append_format_with(Arguments)` + макросы `utl_format!`/`utl_append_format!` (C-printf va_list не переносится).

## Отклонения от C++ (только места с UB/крэшем)

- `Replace(target=NULL)` в C++ зовёт `V_strlen(NULL)` до проверки (UB); `Replace("")` зацикливается (шаг `+0`). Здесь оба случая → 0, без изменений.
- Сравнения с NULL `const char*` (`strcmp(s, NULL)` — UB) → NULL трактуется как `""` (как `String()`).
- `Append(ptr, cbLen)` при `cbLen > strlen(ptr)` читает чужую память; здесь длина clamp'ится до среза.
- `AppendRepeat` с отрицательным `cCount` (в C++ — огромный `size_t`) → clamp в 0.
- `Access()`/`DetachRawPtr()`/`SetPtr()` без терминатора `\0` (в Rust — `&[u8]`/`Vec<u8>`/`Option<Vec<u8>>`); преаллокация заполнена нулями.
- `format_with`: C-printf-спецификации не поддерживаются; `""`-результат форматирования через `SetValue` даёт NULL (как в C++ на POSIX-ветке с `vasprintf`).
- `Validate()` (только под `DBGFLAG_VALIDATE`, внешний `CValidator`) не портирован.

## Тесты

`cargo test` — 31 passed. Покрытие: NULL/empty-semantics, преаллокация, clone-пустой-валидной → NULL, interior-NUL-хвосты в Append/SetDirect, append_char(0)-нюансы, сравнения через `String()`, swap/detach/set_ptr, case-конверсии, secure_zero/wipe, replace (в т.ч. непересекающиеся и самозамена — валидная пустая строка, caseless), index/starts/ends, whitespace-помощники, append_hex, format/append_format (+макросы), truncate_utf8 (ASCII, многобайтовые, overshoot капа, обрезанные/битые последовательности, NULL → false), caseless-функторы, хэши (векторы MurmurHash3 seed 1047 по длинам 0/1/2/3/4/5/11 + согласованность с `Eq`).

`cargo fmt --check` — чисто; `cargo clippy --tests` — без предупреждений.

## FIX PASS (центральный прогон 28 passed / 2 failed → 31 passed / 0 failed)

Суд по C++ (`xash3d/mainui/miniutl/utlstring.cpp/.h`, `generichash.h`): в обоих фейлах виноваты ожидания тестов, прод-код не тронут.

- `hashing`: тест ждал `0x7a2b9c47` для пустой строки; реализация давала `0x15c71410`. Для `""` хэш канонического MurmurHash3_x86_32 с seed 1047 равен `fmix32(1047) = 0x15c71410` (константы и шаги body/fmix подтверждены in-tree `HashInt64` в `generichash.h:74-88` и независимой питон-реализацией). Ожидание исправлено, добавлены векторы по границам body/tail и caseless.
- `truncate_utf8_reproduces_original_off_by_one`: тест ждал `false` для валидного `é`, реализация возвращала `true`. В C++ сдвига на байт в эффекте нет: вызов `BVerifyValidUTF8Continuation(unBytes, n, pbCharacters + 1)` + индекс `pbCharacters[i + unStart]` внутри дают суммарно `orig[1 + unBytes + i]` — ровно continuation-байты символа. Проверено дословной C++-выжимкой `utlstring.cpp:448-545` (`é` → ok=1 без изменений; `€x`, эмодзи+`!` → ok=1; битый второй continuation → ok=0, обрезка перед символом). Тест переписан под C++-семантику (3- и 4-байтные валидные символы различают настоящий off-by-one).
