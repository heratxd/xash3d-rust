# W3-B143 — xash3d/mainui/unicode_strtools.cpp (673) + unicode_strtools.h (88)

Порт пары в Rust, ноль зависимостей. Вся логика — REAL поверх
срезов `&[u8]`/`&[u16]`/`&[u32]`/`&mut [..]` и Vec/String-хелперов;
C-указатели заменены срезами, возвращаемые указатели — смещениями
`usize`. Заглушек нет.

## API done (REAL)

Типы/политика (`unicode_strtools.h:35-58`):

- `qboolean = i32`, `byte = u8` — dedup из `extdll_menu.h:78-79`;
  `uchar16 = u16` / `uchar32 = u32` (+ CamelCase-алиасы `UChar16`/
  `UChar32`) — из заголовка (не-Windows ветка); `WChar = u32`
  (32-битный Linux `wchar_t`).
- `EStringConvertErrorPolicy` — все 6 именованных значений как есть
  (0/1/2/4/5/6), флаги `_STRINGCONVERTFLAG_*` — associated consts;
  `bits()` для битовых проверок как в C, `from_bits(i32) -> Option`
  (неизвестные комбинации типа 3/7 -> `None`).

Одиночные конверсии:

- `Q_IsValidUChar32` (cpp:40) — дословно, включая wrapping-вычитания.
- `Q_UTF32ToUChar32` (cpp:48), `Q_UTF16ToUChar32` (cpp:238) — с
  сохранением различия арифметики: UTF-32 декодер unsigned
  (`wrapping_sub`), UTF-16 — signed promotion до `i32`, как в C++.
  Следствие-квирк (воспроизведён и покрыт тестом): одиночный
  high-surrogate + младший второй элемент (или терминатор 0 при
  срезе длиной 1) в UTF-16 комбинируется в валидный кодпоинт
  (напр. `[0xD800, 'A'] -> U+2441`, съедено 2, без ошибки),
  а в UTF-32 тот же вход даёт `'?'`/ошибку/съедено 1.
- `Q_UChar32ToUTF32Len`/`Q_UChar32ToUTF32` (cpp:79/85),
  `Q_UChar32ToUTF8Len` (cpp:173), `Q_UChar32ToUTF16Len`/
  `Q_UChar32ToUTF16` (cpp:185/191), `Q_UChar32ToUTF8` (cpp:207) —
  энкодеры пишут в срез-приёмник, возвращают число записанных
  элементов; короткий приёмник — пишется влезающее (в C — UB).
- `Q_UTF8ToUChar32` (cpp:307) — полный порт определяет декодера,
  включая overlong-минимумы, CESU-8 (6 байт -> один символ) и число
  съеденных байт при ошибке; отсутствующие байты = 0 (как чтение
  терминатора в C).
- `V_UTF8ToUChar32` (cpp:662) — возвращает флаг ошибки как
  `qboolean` (1 = ошибка), квирк оригинала сохранён.

Конвертеры строк (шаблон `Q_UnicodeConvertT`, cpp:101-170, ->
приватный `unicode_convert_t`): `Q_UTF8ToUTF16`, `Q_UTF8ToUTF32`,
`Q_UTF16ToUTF8`, `Q_UTF16ToUTF32`, `Q_UTF32ToUTF8`, `Q_UTF32ToUTF16`
(cpp:269-302). Сохранены: `cubDestSizeInBytes`, лимит
`nMaxOut = cub/sizeof - 1`, терминатор, возврат
`(nOut+1)*sizeof`, SKIP = вычесть записанное, FAIL = `dest[0]=0`
и возврат 0, REPLACE (в т.ч. ASSERT_REPLACE) = оставить `'?'`.
Бит ASSERT (4) в шаблоне игнорируется — так же и здесь.

Строковые функции:

- `Q_UnicodeValidate` (cpp:382, CESU-8 запрещён), `Q_UnicodeLength`
  (cpp:399), `Q_UnicodeAdvance` (cpp:417, -> смещение).
- `Q_IsMeanSpaceW` (cpp:514; в заголовке объявление закомментировано
  с `uchar16`, определение принимает `uchar32`) и `Q_IsDeprecatedW`
  (cpp:552) — полные таблицы.
- `StripUnprintableWorker` (cpp:614) — in-place компакция,
  `>= 0x20 && !deprecated && != 0x2026`, хвост за новым нулём не
  затирается; возвращает число сохранённых элементов.
- Приватный `strip_whitespace_worker_with` (cpp:585, в C++ `static`):
  сзади режутся `iswspace` + mean-space, спереди только `iswspace`
  (асимметрия оригинала).
- `Q_StripUnprintableAndSpace` (cpp:637) — дословно, включая:
  работу через UTF-16 буфер размера `cch+1`, исходную длину
  `cwch-1` для whitespace-сканера (при убранном непечатном
  хвостовые пробелы из-за нуля/stale после компакции не режутся —
  покрыто тестом) и возврат только `bStrippedAny`.
- `Q_UnicodeRepair` (cpp:670) — in-place UTF-8->UTF-8, SKIP,
  лимит 65535 байт; возврат с терминатором.
- `Q_AdvanceSpace` (cpp:431), `Q_ReadUToken` (cpp:439) — wide-версии
  поверх `&[WChar]`: кавычки, `\"`/`\n` только в кавычках, усечение
  по `tokenBufferSize - 1`; возвращают смещение.
- Хелперы (не из C++, помечены в доках): `utf8_to_utf16_vec`,
  `utf16_to_utf8_vec`, `utf16_to_string` (без терминатора;
  FAIL -> пустой результат), `q_unicode_repair_string`,
  `q_strip_unprintable_and_space_string` (через `strlen`-семантику:
  обрезают по первому `\0`).

Engine deps (dedup):

- `iswspace` (`<wctype.h>`) — единственный внешний выход:
  трейт `WideCharClassifier` (помечен dedup), дефолт
  `DefaultWideCharClassifier` на `char::is_whitespace`; для
  `Q_AdvanceSpace`/`Q_ReadUToken`/`Q_StripUnprintableAndSpace`
  есть `*_with(&dyn WideCharClassifier)` варианты
  (`q_advance_space_with`, `q_read_utoken_with`,
  `q_strip_unprintable_and_space_with`).
- `malloc`/`strlen` из `Q_StripUnprintableAndSpace` заменены
  `Vec<u16>` + поиском первого нуля (ноль-аллокационный/падений
  при отказе памяти в Rust нет).

Тестов 17: границы валидности; энкодеры UTF-8/16/32 (точные байты,
суррогатные пары); декодеры UTF-8 (все длины, CESU-8, overlong,
ошибки по позициям), UTF-16 (signed-квирк), UTF-32 (unsigned-
контраст); конвертеры всех 6 направлений (roundtrip + счётчики
байт); политики REPLACE/SKIP/FAIL и ASSERT-варианты; усечение
приёмника и nMaxOut=0; validate/length/advance/`V_`-обёртка;
таблицы mean-space/deprecated; `StripUnprintableWorker`;
`Q_StripUnprintableAndSpace` (3 сценария + String); repair
(SKIP, CESU->UTF-8); токенизатор (кавычки, экраны, лимит буфера,
пустой вход); кастомный классификатор пробелов; Vec/String-хелперы.

## Stub

Нет. N/A: null-ветка шаблона `Q_UnicodeConvertT` (cpp:144-168) —
см. NEEDS.

## NEEDS

- `Q_UnicodeConvertT` с `pOut == NULL` («вычислить размер») в
  оригинале багнута: `nOut` в этой ветке никогда не увеличивается,
  при SKIP уходит в минус, возврат не зависит от длины входа
  (вызывающих с null в дереве не найдено — grep по `xash3d/`).
  Как срезовый API она не портирована; размер считается через
  `*_len`-функции декодеров/энкодеров и Vec-хелперы. Если внешнему
  коду вдруг понадобится байт-в-байт null-семантика — это отдельный
  сознательный баг-фикс, а не порт.
- `WideCharClassifier` по умолчанию (`char::is_whitespace`) — не
  локалевый libc `iswspace`: на экзотических кодпоинтах поведение
  может разойтись с процессом в C-локale/UTF-8 locale. Интегратор:
  подать классификатор-обёртку над libc `iswspace` (dedup с общим
  libc-слоем мейн-крейта) через `*_with`-варианты.
- `Q_ReadUToken`: C++ предполагает `token` ёмкостью ровно
  `tokenBufferSize`; здесь лимит дополнительно ограничен длиной
  среза `token` (запись за буфер в C — UB), а пустой `token`
  возвращает позицию после пробелов вместо UB-записи `*token=0`.
- Короткие приёмники в `Q_UChar32ToUTF*`/`unicode_convert_t`:
  пишется только влезающее в срез; в C — UB при переполнении.
- `EStringConvertErrorPolicy::from_bits` не принимает комбинации
  битов вне именованных значений (3, 7, ...), которые C++ приняла
  бы побитово (SKIP проверялся бы первым).
- `WChar = u32`: соответствует Linux-сборке (`wchar_t` = i32 по
  битам). Windows-ветка заголовка (`uchar16 = wchar_t`, 16 бит) не
  представлена; при интеграции с Windows-целью типы
  `uchar16`/`WChar` нужно пересмотреть вместе с общим слоем.
- Дубли типов для dedup при слиянии: `qboolean`/`byte`
  (`extdll_menu.h`), `uchar16`/`uchar32` (заголовок этого файла),
  `WChar`. Кроме того, в дереве существует близнец этого файла
  `engine/unicode_strtools.cpp` (ссылочные комментарии в cpp) —
  при наличии его порта оставить одно каноническое определение.
- `Q_IsMeanSpaceW` в заголовке закомментирована с параметром
  `uchar16`, определение — `uchar32`: портировано определение.
- Тесты (PASS 1): локально проверено `cargo test` (target в /tmp) —
  17 passed; центральный перезапуск — на стороне оркестратора.

## MAINUI MENU (2026-12-19, аудит)

Аудит против `unicode_strtools.cpp/.h`: REAL всё (декодеры/энкодеры
UTF-8/16/32, tokenizer, классификатор). Заглушек нет; null-ветка
`Q_UnicodeConvertT` намеренно не портирована (багнута в C, вызывающих нет).
Интегратор: `WideCharClassifier` при нужде — обёртка над libc iswspace.
Тесты: `17 passed; 0 failed; 0 ignored` (baseline).

