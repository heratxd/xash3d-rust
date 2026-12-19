# W2-B027 — `engine/client/client.h` → Rust (w2_b027, edition 2021, zero deps) + FIX PASS

Источник: `xash3d/engine/client/client.h` — `client_t`, `client_static_t`,
`clgame_static_t`, `menu_static_t`, `frame_t`, `runcmd_t`,
`cl_predicted_data_t`, enum'ы `connstate_t`/`scrshot_t`/`scrstate_t`,
`CL_EDICT_NUM` и др. Прод-раскладка полей — 1-в-1 с C (см. `src/lib.rs`).

## FIX PASS (суд по C: виноват тест, не реализация)

Было (центр, `--test smoke`): 13 passed / 1 failed — `large_structs_sizes_only`
(`tests/smoke.rs:44`): `left: 3731884 right: 3731888`.
Стало: `cargo test` — 14 passed / 0 failed (10 lib + 4 smoke), doc-tests 0.

Причина: тест требовал `offset_of!(client_t, lostpackets) + 4 == size_of::<client_t>()`,
т.е. что `lostpackets` — последнее поле без хвостового паддинга. По C
(`client.h:212-213`) `lostpackets` — действительно последнее поле и `int`, но
`client_t` содержит `double`/указатели, поэтому `align = 8` и `sizeof` кратен 8:
после последнего `int` идут 4 байта хвостового паддинга. В Rust `[repr(C)]` —
та же ABI-семантика (LP64): `offset(lostpackets) = 3731880`, конец поля =
3731884, `size_of::<client_t>() = 3731888`. Общий C-кейс `struct { double; int; }`
даёт end=12 при sizeof=16 — то же правило. Прод-код (`client_t` в `src/lib.rs`)
не трогался; правки только в тестах:

- `tests/smoke.rs`: вместо ложного `+4 == size` — `align_of::<client_t>() == 8`,
  `offset(lostpackets) == 3731880`, `size == 3731888`, `offset + 4 + 4 == size`.
- `src/lib.rs` (только `#[cfg(test)]`): те же три проверки добавлены в
  `large_struct_offsets_only`, чтобы хвост был закреплён и в lib-тестах.

Остальное (константы/enum'ы, размеры деф-структур, дефолты, `CL_EDICT_NUM`)
тестами уже покрыто и проходило до фикса.
