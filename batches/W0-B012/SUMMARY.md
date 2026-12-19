# W0-B012 — порт `xash3d/engine/common/crtlib_inline.h`

Источник: `crtlib_inline.h` (1057 строк, header-only inline C-string helpers).
Трогал только `batches/W0-B012/`. Пакет `w0_b012`, edition 2021, **zero deps**,
без `libc`. `cargo test`: **19/19 зелёных**, варнингов нет.

## Что в файле

Только строковые хелперы, двух вариантов компиляции:

- `XASH_FASTSTR` — word-at-a-time (выравнивание + SWAR `HAS_NULL`-magic),
  собирается движком (`engine/CMakeLists.txt`: `-DXASH_FASTSTR`);
- `XASH_SKIPCRTLIB` — побайтовые циклы (fallback).

`HAVE_EFFICIENT_UNALIGNED_ACCESS` нигде в дереве **не определяется** — значит
alignment-ветки FASTSTR активны, и наблюдаемая семантика C там местами
зависит от выравнивания указателей (см. «Семантика» ниже). Закомментированные
sanity-checker'ы (строки 272–300, 881–934) — мёртвый код в `/* */`, не портировались.

## API (Rust, `src/lib.rs`)

39 публичных функций + 2 константы, имя C — в doc-комментарии каждой («C: `Q_…`»).

| C | Rust |
|---|---|
| `ALIGNOF(x)` | `alignof_addr(usize) -> usize` (const fn), `alignof_ptr<T>(*const T)` |
| `IS_UNALIGNED(x)` | `is_unaligned_addr` (const fn), `is_unaligned_ptr<T>` |
| `HAS_NULL(x)`, `himagic`/`lomagic` | `has_null(u32) -> bool` (const fn), `HIMAGIC=0x80808080`, `LOMAGIC=0x01010101` |
| `Q_strlen` | `q_strlen(Option<&[u8]>) -> usize` |
| `Q_strcpy` / `Q_strcpy_unaligned` | `q_strcpy(&mut [u8], Option<&[u8]>) -> usize` / `q_strcpy_unaligned` |
| `Q_strncpy` / `Q_strncpy_unaligned` | `q_strncpy(.., size) -> usize` / `q_strncpy_unaligned` |
| `Q_strcat` | `q_strcat(&mut [u8], Option<&[u8]>) -> usize` |
| `Q_strncat` | `q_strncat(&mut [u8], Option<&[u8]>, size) -> usize` |
| `Q_strchr` / `Q_strrchr` | `q_strchr(Option<&[u8]>, u8) -> Option<usize>` / `q_strrchr` (индекс вместо указателя) |
| `Q_strcmp` / `Q_strcmp_unaligned` | `q_strcmp(Option<&[u8]>, Option<&[u8]>) -> i32` / `q_strcmp_unaligned` |
| `Q_stricmp` / `Q_stricmp_unaligned` | `q_stricmp` / `q_stricmp_unaligned` |
| `Q_strncmp` / `Q_strncmp_unaligned` | `q_strncmp(.., n: i32) -> i32` / `q_strncmp_unaligned` |
| `Q_strnicmp` / `Q_strnicmp_unaligned` | `q_strnicmp` / `q_strnicmp_unaligned` |
| все 17 функций выше | `unsafe fn *_ptr` — точный C-контракт на сырых указателях (`q_strlen_ptr -> i32`, `q_strchr_ptr -> *const u8`, копии -> `usize`), каждый с `# Safety` |

Итого: 17 уникальных C-функций + 3 макроса; 19 безопасных slice-функций
(включая `alignof_ptr`/`is_unaligned_ptr`), 3 `const fn`, 17 `unsafe` ptr-зеркал.

## Конвенции slice-API

- `&[u8]` — C-строка: конец на первом `0` или на конце слайса; байты после
  первого NUL игнорируются, как в C.
- `Option<&[u8]>`: `None` = C `NULL` (там, где C проверяет NULL: strlen → 0,
  копии → 0, сравнения → сентинел 0/-1/+1).
- Копии возвращают C-return: длину исходной строки; `cat`-семейство —
  would-be длину. Записи ужимаются в границы слайса (+ явный `size`), где C
  писал бы за буфер, — это задокументировано по функциям.

## Семантика / отклонения (проверено на живом C-заголовке)

Ключевые места сверены компиляцией настоящего `crtlib_inline.h` (gcc, FASTSTR)
с обеих alignment-конфигураций; выводы — в doc-комментариях `lib.rs`:

- **Word-trick заменён байтовыми циклами** — чистая производительность,
  наблюдаемый результат тот же (для well-defined входов).
- **`Q_strncat` в FASTSTR alignment-зависим** (верифицировано): aligned-tail
  капит результат в `size` символов и возвращает `size`
  (`dst="ab"`, size=4 → `abcd\0`, ret=4), misaligned-делегация в
  `Q_strncpy_unaligned` капит в `size-1` и возвращает would-be
  (-> `abc\0`, ret=6), а при `strlen(dst) > size` `size-len` андерфлоуится
  и C дописывает всё подряд (ret=10 при size=3 — баг). Порт канонизирует
  well-defined байтовую семантику (`*_unaligned` = SKIPCRTLIB): кап `size-1`,
  return всегда would-be, при `dst_len >= size` ничего не дописывает.
- **`Q_strncmp` с отрицательным `n`**: `*_unaligned` и aligned-tail дают
  unlimited-until-diff/NUL (верифицировано: -1), aligned-head при обоих
  unaligned-указателях — 0 (`len++ >= n`). Порт = unlimited (цикл unaligned
  воспроизведён дословно, включая `n==0 → 0` и «читает байт n+1, но не сравнивает»).
- **`Q_strchr` пропускает индекс 0** (pre-increment баг в C) — сохранён:
  `q_strchr("abcabc",'a') == Some(3)`, терминатор находится (`0 → Some(6)`),
  пустая строка → `None`. `Q_strrchr` индекс 0 включает, терминатор — нет.
  Асимметрия как в C, верифицировано.
- Сравнения — **unsigned byte** (FASTSTR кастит к `byte`): `"\xff" > "a"`
  (SKIPCRTLIB сравнивает signed char и дал бы -1). Case-fold только ASCII `a-z`.
- `*_unaligned` в C NULL не проверяет (дeref) — в slice-версии сентинел
  сохранён, в `*_ptr` не-nullness ушла в `# Safety`-контракт.

## Заглушки

Нет. OS-зависимого в файле нет; `todo!()` не понадобился. `NOASAN`
(compiler-атрибут снятия ASan) в Rust эквивалента не имеет — просто опущен.

## Тесты (19, известные значения)

Макросы (`alignof` на 0x1000+n, `has_null` на 0/0x01010100/`'abcd'`/0x80808080/
LOMAGIC/0xFFFFFFFF), `q_strlen` (None/пустая/embedded NUL/без NUL), strcpy
(обычный/truncated dst/None/empty dst), strncpy (size 10/4/5/1/0, src None,
size > slice), strcat (append/empty/truncated бы slice/None), strncat
(fits/truncation size=4/5-char cap size=6/dst>size/dst==cap/size=0/None/slice clamp),
strchr/strrchr (quirk с индексом 0 и терминатором), strcmp/stricmp
(-1/0/1, префиксы, unsigned 0xFF/0x80, `Z` vs `a`, NULL-сентинел всех cmp),
strncmp/strnicmp (n=0/3/4/6/10, n<0 unlimited), все `*_ptr` зеркала
(включая NULL-аргументы и `offset_from` для strchr/strrchr).

Спорные значения (strncat truncation, strchr-скип, n<0, signedness) дополнительно
верифицированы запуском оригинального заголовка под gcc — расхождения с
traced-выводами FASTSTR alignment-path зафиксированы в doc-комментариях.

## NEEDS

- Ничего engine-зависимого: файл самодостаточен. Осталось только:
  - решить на уровне движка, нужна ли aligned-tail семантика `Q_strncat`
    (`size` chars + return `size`) вместо канонизированной would-be —
    сейчас поведение порта совпадает с misaligned C и SKIPCRTLIB;
  - `NOASAN`-атрибута в Rust нет (если ASan-инструментация будет важна,
    аналогичных unsafe-циклов это не ломает: ptr-версии — обычные чтения).
