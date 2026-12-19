# W3-B206 — xash3d/mainui/miniutl/bitstring.{cpp,h}

Источник: `bitstring.h` (584 строки) + `bitstring.cpp` (250 строк).
Файлов: 3 (`Cargo.toml`, `src/lib.rs`, `SUMMARY.md`). Deps: 0. Package `w3_b206`, edition 2021.
PASS 1. Локально прогнано `cargo test` (target в /tmp): 34 passed; release build ок — центральный прогон за оркестратором.

## Сделано (реальная логика, побитово как в C++)

- Константы/таблицы: `LOG2_BITS_PER_INT=5`, `BITS_PER_INT=32`, `G_BIT_STRING_END_MASKS[32]` (дословно из .cpp), `get_end_mask(num_bits)` = таблица[numBits%32], `calc_num_ints_for_bits` = (n+31)/32, `bit_string_bit`/`bit_string_int` (макросы BitString_Bit/Int; бит 31 — через u32, паттерн INT_MIN без дебаг-паники на сдвиг).
- `CVariableBitStringBase`: сохранена двойственность хранилища дословно — `m_num_ints==1` → инлайн `m_i_bit_string_storage`, `>1` → хип `m_p_int: Option<Vec<i32>>`, `==0` → «null» (пустой срез). `AllocInts`/`ReallocInts`/`FreeInts` — переходы 0/1/heap 1-в-1 с оригиналом (вкл. stale-значение инлайн-стораджа при shrink в 1 int). `new_with_num_bits`: Assert(numBits) → panic при <=0. `Resize` — построчно с оригинала: маска конца берётся от СТАРОГО размера (m_num_bits обновляется последним), новые инты зануляются от oldIntCount, при shrink>1→1 паддинг не трогается. `Clone` = copy-ctor (пустой → занулённый; иначе alloc+memcpy), `assign` = operator= (Resize+memcpy), `Drop` = FreeInts. `validate_operand`: assert_eq размеров.
- `CFixedBitStringBase<const NUM_BITS: i32>`: инты Vec'ом длины `NUM_INTS=(NUM_BITS+31)/32` (const-generic array len выражениями не стабилизированы); `BitCountToEndMask_t<k>` == та же таблица — `get_end_mask` общий. `Resize`/`ctor(int)`: assert_eq NUM_BITS. `ValidateOperand`: no-op.
- `CBitStringT<B: CBitStringBaseOps>`: все операции с out-параметром как в C++ — `and`/`or` (валидируют оба операнда и out) / `xor` (валидации НЕТ — пропущена в оригинале, сохранено: короткий операнд паникует на индексе, длинный хвост игнорируется) / `not` (валидирует out; побитово по всем интам, паддинг становится 1) / `copy` (валидирует out, assert out!=this, memcpy только GetNumInts() интов). Циклы реверсивные как в C++. `get_bit`/`set_bit`/`clear_bit` с assert диапазона. `set_all_bits`/`clear_all_bits` — memset по всем интам (паддинг тоже), пустой — no-op (guard GetInts()!=NULL).
- Побочные эффекты const_cast сохранены: `is_all_clear` чистит паддинг последнего инта (персистентно), `is_all_set` его выставляет, `debug_print_bits`/`save_bit_string` чистят, `load_bit_string` чистит до загрузки. Реализовано через UnsafeCell + методы трейта `clear/set_end_padding` — сигнатуры `&self` как в C++. Пустой (0 интов) C++ индексирует [-1] (UB) → здесь vacuous true / no-op (задокументированное расхождение).
- Свободные функции: `debug_print_bit_string_bits` (Msg -> stdout: биты по порядку интов, LSB-first, потом '\n'), `save_bit_string` (EnsureCapacity(TellPut+4n) + PutInt), `load_bit_string` (GetInt по интам); методы `save/load_bit_string`/`debug_print_bits` на шаблоне — с теми же именами.
- `CBitString` / `CFixedBitString<N>` — type alias'ы шаблона (C++-наследование ради forward declaration в Rust ненаблюдаемо). Конструкторы: `new()`, `new_with_num_bits(n)`. Пробросы базы: `size`/`resize`/`get_num_ints`/`get_ints`/`get_ints_mut`/`is_fixed_size`/`get_end_mask` (+ Deref/DerefMut на базу, `base()`/`base_mut()`/`into_base()`).
- Специализации `<128>` (And/IsAllClear/Copy, развёрнутые на 4 инта): семантически тождественны generic-циклу (end mask при 128 бит = 0, fixed ValidateOperand = no-op) — покрыты тестом, отдельной реализации нет (stable Rust без специализации).

## API / Трейты (dedup)

- `CBitStringBaseOps` (← шаблонный параметр BASE_OPS + ctor-требования): `zeroed_default`, `with_num_bits_ctor`, `is_fixed_size`, `size`, `resize`, `get_num_ints`, `get_ints`, `get_ints_mut`, `validate_operand`, `get_end_mask` + портово-внутренние `clear/set_end_padding`.
- DEP-LOCAL типы (помечены в коде, под замену при dedup):
  - `CUtlBuffer` (← `CUtlBuffer` из utlbuffer.h, только используемая поверхность): `new`/`ensure_capacity(i32)` (reserve)/`tell_put`/`tell_get`/`put_int`/`get_int` (паника при выходе за конец) + хелперы `len`/`is_empty`/`as_bytes`. Бинар: little-endian (нативный int в binary CUtlBuffer на x86/x64). PutInt двигает put-курсор, GetInt — get-курсор; roundtrip save→load из одного буфера работает.
  - `CValidator` (← `CValidator`): `push(name, ptr, pch_name)`/`claim_memory(ptr)`/`pop` (+ `depth`/`claimed_count`). `CVariableBitStringBase::validate` под `#[cfg(debug_assertions)]` — зеркало DBGFLAG_VALIDATE.

## Стабы / упрощения

- Расширение видимости: `get_end_mask` у variable-базы в C++ protected — здесь pub (у fixed и так public «for test code»); ctor'ы баз pub (в C++ protected).
- Хранилище: malloc-инициализация заменена нулевым Vec — у всех вызывающих C++ alloc сразу следует memset/ClearAllBits/memcpy, наблюдаемо тождественно.
- В C++ out-параметры могут алиасить операнды (in-place через указатели); в safe Rust `&mut out` не алиасит `&self`/`&other` — borrow-rule расхождение сигнатуры (поведение при не-алиасинге идентично). `Clone` у шаблона — неявный C++ copy-ctor.
- `Validate` только в debug_assertions (в release отсутствует, как при неопределённом DBGFLAG_VALIDATE в C++).

## NEEDS

- Dedup: `CUtlBuffer` и `CValidator` заменить центральными типами utlbuffer/validator при интеграции (помечены `DEP-LOCAL` в коде); проверить endian-семантику PutInt/GetInt центрального буфера против LE здесь.
- Внутренняя мутация через UnsafeCell: `get_ints(&self) -> &[i32]` + последующий `is_all_clear`/`is_all_set` на том же объекте — та же опасность алиасинга, что у C++-указателей; безопасная обёртка сознательно не вводится ради сохранения сигнатур.
- Тесты: 34 юнита в `src/lib.rs` (таблица масок vs формула, границы calc/bit, variable ctor panic'и, bit31/32, set/clear-all с паддингом, персистентные маски паддинга, and/or/xor/not/copy, xor-без-валидации panic и хвост длинного операнда, resize grow-across/same-count/shrink-to-1/to-0/from-default со stale-стораджем, clone/assign, save-load roundtrip метод+free, маска паддинга перед save, debug print, fixed 128/5/64 + panic'и resize/ctor, deep clone fixed, validate-claim только для multi-int). Локально: 34 passed, release build ок (оркестратор перепроверит центрально).
