# W3-B059 — libmpg/index.c + index.h → Rust (PASS 1)

Источник: `xash3d/engine/common/soundlib/libmpg/index.c` (155 строк) +
`index.h` (45 строк), Uncle Mike, GPL-3.0-or-later.
Крейт: `w3_b059`, edition 2021, ZERO deps, `src/lib.rs`.

## Что в файле на самом деле

Чистая логика seek-таблицы mpg123: разрежённый индекс
«номер кадра → байтовый offset в потоке». **IO в паре нет совсем**:
заполнение — вызывающий `parse.c` (`FI_NEXT(index, fr->num)` → `fi_add`),
чтение — `frame_index_find` в `frame.c` + `reader.c` (соседние батчи,
в эту пару не входят). Аллокация — `realloc`/`free`, шаг shrink/grow —
автоматическое разрежение при переполнении.

## API counts

| Сущность | C | Rust | Статус |
|---|---|---|---|
| Структура `frame_index_t` | 1 (6 полей) | 1 `FrameIndex` (те же 6 полей, `data: Vec<MpgOffT>`, инвариант `data.len()==size`) | REAL |
| Макрос `FI_NEXT(fi, framenum)` | 1 | 1 `FI_NEXT!` + метод `is_next` | REAL |
| Публичные функции | 6 | 6 методов + 6 free-обёрток с теми же именами | REAL |
| Static-хелперы (`fi_next`, `fi_shrink`) | 2 | 2 приватные fn | REAL |
| `mpg_off_t` (из `mpg123.h:52`, не в паре) | `typedef long` | 1 алиас `MpgOffT = c_long` | DEDUP |
| EXTRA (не из C, помечены в коде) | 0 | `Default/entries/find/find_entry/seek_source`, trait `ByteSource` + `MemByteSource` | REAL, вне C-счёта |
| Stub / `todo!` | — | 0 | — |

Публичные C-функции 6/6 REAL: `fi_init`, `fi_exit`, `fi_resize` (0/-1),
`fi_add`, `fi_set` (0/-1), `fi_reset`. Все ветки и порядок операций
сохранены, включая: shrink при `fill==size` с проверкой `next != framenum`
(кадр может «отвалиться» после смены step), grow вместо shrink при
`grow_size > 0`, недостижимость shrink ниже 1 записи, `fi_set` ставит
`step` после `resize`, `fi_reset` не трогает `size`/`grow_size`.

## Тесты (в `src/lib.rs`, 10 шт.)

Shrink-волны при step 1→2→4 с пропуском кадров вызывающим циклом,
grow вместо shrink, пол `size=1`, resize-shrink+truncate, resize в 0
с клампом fill, resize `usize::MAX` → -1 без изменения состояния,
`fi_set` с offsets и с `None`, `fi_reset`/`fi_exit`, find/seek_source.

## NEEDS

1. **DEDUP `MpgOffT`:** локальный `c_long` (Linux = i64, как C `long`).
   При дедупликации заменить каноническим типом mpg123-батчей
   (`mpg123.h:52`); на Windows C `long` = i32 — `c_long` это уже отражает.
2. **DEDUP `ByteSource`:** в `index.c` IO нет, trait введён локально под
   EXTRA `seek_source` (аналог `r_lseek` из reader-контракта). Батч
   `frame.c`/`reader.c` должен переиспользовать этот же trait вместо
   своего; `find/find_entry` — только индексная часть `frame_index_find`,
   fuzzy-ветка и `state_flags` остаются в том батче.
3. **Отклонения от C (осознанные):** хвост `data[size..]` не
   неинициализированная память, а нули; ошибки аллокации — `-1` через
   `try_reserve_exact` вместо `realloc`-NULL (shrink side-effects при
   неудаче сохраняются как в C); `fi_set` с коротким срезом паникует
   вместо UB `memcpy`; переполнения `fill*step`/`step*2` — wrapping
   вместо UB. Поля структуры публичны как в C — инвариант
   `data.len()==size && fill<=size` поддерживают только методы.
4. **PASS 1:** cargo test централизованно оркестратором; правки вне
   `batches/W3-B059/` не делались.
