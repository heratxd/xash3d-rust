# W3-B212 — strtools.h/.cpp → Rust (PASS 1)

Источник: `xash3d/mainui/miniutl/strtools.h` (86 строк) + `strtools.cpp` (444 строки).
Крейт: `batches/W3-B212/` (`w3_b212`, edition 2021, ZERO deps, `src/lib.rs`).
На диске до работы был только `Cargo.toml` — `src/lib.rs` отсутствовал. Финальный файл произведён параллельным заходом и затем проверен/исправлен аудитом (фикс `v_strcmp` + тесты).
Трогнут только `batches/W3-B212/`.
Проверка: `cargo test` и `cargo test --release` — 15 тестов, все passed. При аудите найдены и исправлены: `v_strcmp`/`v_memcmp` (libc-семантика: unsigned + разность, а не знаковый -1/0/1; см. ниже), `FixedWriter::write_str` (`saturating_sub` вместо `limit - written` — иначе паника при переполнении на второй `write_str`); добавлены тесты на `"\xff"` vs `"a"`. Замечание: `lib.rs` пишется параллельным агентом — перед центральным прогоном проверить дату/мд5, что нет активного писателя.

## Что портировано (REAL)

Модель: C `char*` (NUL-строка) → `&[u8]`, эффективная длина — до первого `0x00` или до конца слайса; вернувшиеся `const char*` → `Option<usize>` (смещение байта). У каждой snake_case функции есть точный C-алиас (`V_strncmp` и т.д.).

- **Сравнения:** `v_strncmp`, `v_strnicmp`, `v_stricmp` (= `strnicmp(INT_MAX)`, inline из хедера), `v_strcmp` (макрос `strcmp`).
- **Поиск:** `v_strnchr`, `v_stristr`, `v_strnistr` (петли перенесены 1-в-1, включая бюджет `n`/`n1` в `strnistr`), `v_strchr`, `v_strstr` (макросы на C-библиотеку).
- **Копирование:** `v_strncpy` (форсит терминатор на последнем записанном байте, остаток dest не трогает), `v_strncat` + константа `COPY_ALL_CHARACTERS = -1` и обёртка `v_strncat_all` под C-дефолт.
- **Формат:** `v_snprintf`, `v_vsnprintf`, `v_vsnprintf_ret` — семантика обрезки как в C (`len >= bufferLen` → `bufferLen-1`, терминатор всегда пишется; точное попадание `len == bufferLen-1` не считается truncation).
- **Split:** `v_split_string2`, `v_split_string` (`AllocString` стал приватным), `&str`-обёртки `v_split_string_str`/`v_split_string2_str`. Сепараторы ищутся через `V_stristr` (регистронезависимо), при равенстве позиций побеждает первый в списке.
- **Тримы:** `v_strip_trailing_whitespace_ascii`, `v_str_trim` + `&str`-обёртки.
- **Хелперы хедера:** `v_isspace` (только ASCII-набор `0x20`, `0x09..=0x0D`), `v_strlen` (`V_strlen` возвращает `(int)strlen`), `v_memcpy`/`v_memmove`/`v_memset`/`v_memcmp`, тип `str_size` (`u32` на Win64, иначе `usize`) + алиас `StrSize`, `path_separator` (макрос из .cpp, в файле не используется).
- **POSIX-макросы хедера (строки 72-84):** `v_strtoll`/`_strtoi64`, `v_strtoull`/`_strtoui64` (пропуск пробелов, знак, `0x`/`0`-префиксы base 0, кламп при переполнении, `-` в unsigned — wrap), `v_atoll`/`_atoi64`, `v_i64toa`/`_i64toa`.

## Сохранённые C-кварки

- `V_strncmp`/`V_strnicmp`: сравнение знаковых `char` (байты ≥0x80 отрицательны, напр. `0xFF < 'a'`); в `strnicmp` знак — уже после фолда `a-z→A-Z`. Стоп на общем NUL.
- `V_strcmp` = libc `strcmp` (в отличие от `V_strncmp`!): сравнение как `unsigned char`, возврат — разность первых разных байт (`"\xff"` vs `"a"` → +158, а не -1; `"ab"` vs `"abc"` → -99). Исправлено при аудите (первоначально ошибочно делегировал в знаковый `v_strncmp`).
- `V_stristr`: пустая игла не матчится никогда; пустая строка → `None`; конец строки посреди матча → немедленный `None`.
- `V_strnistr`: `n` декрементится и по позициям главной петли, и по символам иглы (`n1`); исчерпание в любом месте = `None`. `"ab"` в `"ab"` требует `n≥2`, `"abc"` в `"xabc"` — `n≥4`.
- `V_strnchr`: поиск `'\0'` невозможен (петля исключает терминатор).
- Split: пустой сепаратор игнорируется (не матчится, бесконечного цикла нет); `include_empty=false` — нет пустых токенов на двойных сепараторах; trailing-сепаратор пустого токена не даёт даже с `include_empty=true` (курсор встаёт на NUL, финальная проверка отказывает); `""` → пустой список в обоих режимах.
- `V_strncat`: любое `max_chars_to_copy <= -1` значит «все» (не только ровно `-1`).
- `V_strncpy`: при `maxLen=3` копирует 2 символа + NUL; байты после исходного NUL не перезаписываются.

## NEEDS / отклонения

1. **`va_list` → `core::fmt::Arguments`:** вызовы вида `v_snprintf(buf, len, format_args!("{} {}", a, b))`; C-форматы `%d/%s` колсайтный порт обязан переписать на Rust `{}`.
2. **Указатели → смещения/длины:** `V_stristr` и др. возвращают `Option<usize>`; `V_strncat` возвращает новую длину строки (C возвращал `pDest`); `V_StrTrim`/`V_StripTrailingWhitespaceASCII` возвращают `usize`-длину (в C `int`/void).
3. **`CUtlVector<char*>` → `Vec<Vec<u8>>`** (токены — байты, без терминатора), `&str`-обёртки используют `from_utf8_lossy` (для UTF-8 ввода байт-идентично). `nSeparators` в `V_SplitString2` заменён длиной слайса. `Purge()` неявный, `PurgeAndDeleteElements` = drop Vec.
4. **NULL-аргументы невозможны** в слайсах; гарды убраны. Конец слайса трактуется как терминатор — чтений за границей нет никогда (в C вызовы требуют NUL внутри буфера).
5. **Безопасность вместо UB:** `buffer_len` клампится к `dest.len()`; `buffer_len==0` в snprintf ничего не пишет и возвращает 0 (в C — `Assert` + запись `pDest[-1]`); отрицательные `count` в debug ловятся `debug_assert!` (C `Assert`), в release петли просто не выполняются, как C `while (n-- > 0)`; в `v_strncat` случай `len >= buffer_size` (C: size_t-underflow + переполнение буфера в `strncat`) — просто ничего не дописывает.
6. **`Assert` → `debug_assert!`** (`cfg(debug_assertions)` ~ `#ifndef NDEBUG`).
7. **Фолд регистра — только ASCII** (C-locale `tolower`); в `V_strnistr` C передаёт знаковый `char` без каста в `unsigned char` (UB по стандарту) — glibc для ≥0x80 возвращает байт как есть, Rust делает то же.
8. **Отброшено как no-op:** SAL-аннотации (`OUT_Z_CAP`, `INOUT_Z_CAP`, `PRINTF_FORMAT_STRING`, `FMTFUNCTION`), `_wtoi` (wide), `TEXT()` (identity), ветка `__MINGW32__`, `V_ARRAYSIZE`-подобных макросов здесь нет.
9. **`_i64toa` игнорирует `base`** — так устроен POSIX-вариант макроса (`sprintf "%lld"`); на Windows ветка с базой была бы другой.
10. **`v_memcpy`/`v_memmove`/`v_memset` клампят длину к слайсам** (C полагается на корректные длины); `v_memcmp` требует `count <= len` обоих (debug_assert), байты за концом читаются как 0.
11. **`v_strchr(s, 0)`** возвращает смещение терминатора (`strlen`) — как C `strchr`; если NUL в слайсе нет, это `s.len()` (C в этом случае читал бы дальше).
