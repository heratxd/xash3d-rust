# W3-B219 — `xash3d/mainui/miniutl/utlrbtree.h` → Rust (crate `w3_b219`)

## Файлы
- `Cargo.toml` — package `w3_b219`, edition 2021, zero deps.
- `src/lib.rs` — порт + тесты (2712 строк, из них ~680 — тесты).
- `SUMMARY.md` — этот файл.
- Исходник: 2089 строк C++ (шаблон `CUtlRBTree<T,I,L,E>` + `CUtlRBTreeBase`).

## Что сделано (REAL, не стаб)
Безопасное RB-дерево на арене: `Vec<Node>` + индексы `i32`, free-list через
`right`, маркер свободного слота `left == self` (как `FreeNode`), сентинел
`INVALID_RBTREE_IDX = -1` (чёрный). ротации/`_InsertRebalance`/`_RemoveRebalance`/
`_LinkToParent`/`_Unlink` (transplant преемника без копирования данных)
транскрибированы 1-в-1 из C++.

API-грuppy (подсчёт по `src/lib.rs` без тестов: 132 `pub fn`, 14 `pub struct`,
1 `pub enum`, 2 `pub trait`, 9 `pub type`, 13 `pub const`):

- Less-functor'ы: трейт `LessFunc<T>` (+ `less_func_ctx`), `LessFn<T>`/`LessFunc_t<T>`
  (fn-pointer, вкл. 3-арг. с ctx), `ClosureLessFunc<F>` (замыкания `Fn`),
  `CDefOps<T>` (`less_func`/`less_func_ctx` через `PartialOrd`),
  `CDefLess<T>` (`<`), `CDefLessReverse<T>` (`>`), `CDefLessPtr<T>` (для `&T`),
  `CDefStringLess`/`CDefCaselessStringLess` (для `&str`/`String`/`str`),
  свободные `string_less_than`, `caseless_string_less_than`,
  `caseless_string_less_than_ignore_slashes{,_bytes}` (логика со слэшами — байт-в-байт),
  `set_def_less_func` (аналог C++ free function).
- `CompareOperands` (битфлаги `K_E_EQUAL/GREATER_THAN/LESS_THAN/*_OR_EQUAL_TO`),
  константы на корне.
- Слушатели баланса: трейт `RBTreeBalanceListener<I>` (5 колбэков, no-op default),
  `CDefRBTreeBalanceListener<I>` (дефолтный `E`), `CRBTreeBalanceListener<A,I>`
  (forwarding-адаптер над owned-таргетом; C++-указатель → `Option<A>`).
- Внутренний неймспейс: `mod internal` (`Links<I>`/`Links_t<I>`, `NodeColor::{Red,Black}`
  + `RED/BLACK`), реэкспорт `Links`, `NodeColor`.
- `CUtlRBTree<T, L=LessFn<T>, E=CDefRBTreeBalanceListener>`: 
  конструкторы `new`/`with_grow_size`/`with_less_func`/`with_balance_listener`/
  `new_sorted` (+ `Default` для `CDefLess`), `set_less_func`/`try_set_less_func`;
  доступ `element{,_mut}`, `get{,_mut}`, `set_element`, `operator[]` (Index/IndexMut),
  `element_by_linear_index{,_mut}`, `is_valid_linear_index`;
  структура `parent/left_child/right_child/is_left_child/is_right_child/is_leaf/is_root/root`;
  аллокация `new_node{,_unconstructed}`, `free_node`, `insert_at` (container-паттерн),
  `ensure_capacity`, `num_allocated`, `cub_allocated`;
  вставка `insert` (owned; дубли = вставка вправо, `insert_duplicates=false` →
  update-in-place как C++), `insert_dup`, `insert_ref`, `insert_slice`,
  `insert_if_not_found` (дубль → INVALID), `find_or_insert`,
  `find_insertion_position` → `InsertionPosition{parent,left_child,is_duplicate}`;
  поиск `find`, `find_first`, `has_element`/`contains`, `find_closest`;
  удаление `remove_at`, `remove`, `remove_all` (+`clear`), `purge`,
  `unlink`/`link`/`reinsert` (публично для container-билдеров; в C++ protected);
  итерация `first/next/prev/last_inorder`, `first/next/last_preorder`,
  `first/next_postorder`, `iterator_next/prev`, `unordered_next` +
  `ProxyTypeIterateUnordered`/`iterate_unordered`, плюс удобства
  `inorder/preorder/postorder_indices`, `iter_inorder`;
  `depth(node)`/`depth_root()`, `count/len/is_empty/max_element/invalid_index`;
  `swap`, `assign_from` (семантика C++ `operator=`: arena-order Insert),
  `Clone` (структурная копия арены), `b_diff_rb_trees` (additions/deletions),
  `is_valid` (stock + UTLTREE_PARANOID проверки), `has_valid_black_height`,
  `is_valid_paranoid` (valid + black-height + BST-порядок по less).

## Стабы / отклонения от C++ (осознанные)
- `CUtlRBTreeBase` слит в `CUtlRBTree` (pMemBase/`sizeof(Node_t)`-пламбинг и
  `CUtlMemory` не портируются); имя базы сохранено как type-alias
  `CUtlRBTreeBase<T,L,E> = CUtlRBTree<T,L,E>`.
- Индекс-шаблон `I` зафиксирован в `i32` (C++ default). `CUtlRBTree<I=uint>`
  варианты (у карт) не поддержаны.
- `V_strcmp`/`V_stricmp` — локальные стабы (`v_strcmp`/`v_stricmp`/`str_cmp`/`str_icmp`,
  последним помечены `INTEGRATOR DEDUP`): unsigned-byte strcmp и ASCII-fold
  stricmp. `strcasecmp` локалезависим для >127 — расхождение только там.
- Учёт `CUtlMemory` (`num_allocated`/`cub_allocated`/grow-doubling) — локальный
  стаб, помечен `INTEGRATOR DEDUP` с `utlmemory`.
- `prev_preorder` — стаб-заглушка: в C++ `Assert(0)` + INVALID; здесь просто INVALID.
- `Validate(CValidator)` под `DBGFLAG_VALIDATE` **не портирован** (нет `CValidator`).
- Макросы `FOR_EACH_RBTREE{,_FAST}`, `DefLessFunc{,Ctx}`, `DECLARE_INLINE_OPERATOR_LESS_2`,
  `MAP_INDEX_TYPE` не портированы как макросы (заменены методами выше).
- `insert(T)` принимает owned значение (C++ `const T&` + copy-construct);
  для ссылочной вставки — `insert_ref(&T)` (где `T: Clone`).
- `SetLessFunc` второй раз — panic (C++ `Assert(0)` без замены); `try_set_less_func` — мягкий вариант.
- `element_by_linear_index` вне диапазона — panic (C++ UB).
- `LessFunc` для `&mut F: FnMut` не поддержан (только `Fn`); мутабельное состояние — через `Cell/RefCell` вручную.

### Фиксы багов снапшота (семантика «как задумано», помечено в коде)
1. `_RemoveRebalance` при NIL `x`: C++ вызывает только при `x != INVALID` —
   black-height ломается на удалении чёрного листа. Здесь фиксап идёт и для NIL
   (мутабельный `sentinel_parent`); цвета сентинела — no-op (в C++ release пишет в `m_Sentinel`).
2. Обёртка `NextPostorder` теряет аргумент `i` при вызове `_NextPostorder` — портирована задуманная семантика.
3. `_NextPreorder`/`_FirstPostorder` ссылаются на несуществующие хелперы — портирована задуманная логика.
4. `BDiffRBTrees`: условие цикла со `stop_on_first` в C++ зацикливается после исчерпания — stop-on-first-difference как задумано.
5. `FindClosest` с criteria без EQ/GT/LT — возврат INVALID вместо бесконечного цикла.

## NEEDS (интегратору)
- DEDUP: `v_strcmp/v_stricmp` ↔ `strtools` (`V_strcmp`/`V_stricmp`), учёт `CUtlMemory`
  ↔ `utlmemory`, `Links`/`NodeColor`/`Index` ↔ общий internal/types модуль при слиянии
  (везде помечено в коде).
- Если мейн-крейту нужны `I=uint32` деревья (CUtlMap и т.п.) — обобщить индексный
  тип трейтом или оставить i32-вариант и адаптировать вызовы.
- `Validate()`-хук под `CValidator`, если появится `utlvalidator` порт.
- Проверить паттерн листенера в контейнерах движка: C++ `CRBTreeBalanceListener`
  держит сырой указатель на контейнер; здесь owned `Option<A>` — при интеграции
  может понадобиться адаптер под `Rc<RefCell<..>>`/индекс в контейнер.

## Тесты
Локально `cargo test` (перепроверено 12.12.26, fix pass): **34 passed, 0 failed**, 0 doc-tests, 0 warnings (`cargo build` чист).
Покрыто: insert/find/дубли/`find_first`/`find_or_insert`/`insert_if_not_found`,
update-in-place, inorder/pre/post обходы, стресс 0..300 (LCG-перестановка,
удаление каждого 3-го + drain по `remove_at`, `is_valid`+black-height после
каждого удаления), `find_closest` по всем criteria, строки/caseless/slashes,
listener-события (ротации/link/pre-unlink) и forwarding-адаптер, `reinsert`
после мутации ключа, linear-index/proxy/free-list reuse, ручной `insert_at`,
swap/assign/clone/purge, `b_diff_rb_trees`, пустое дерево и INVALID-гарды,
panic на двойном `set_less_func`, `CDefLessPtr`.

## Fix pass W3-B219 — E0207 (12.12.26)
- E0207 из лога (`src/lib.rs:618` в том снапшоте): `impl<T, L, E> Default for
  CUtlRBTree<T, fn(&T,&T)->bool, CDefRBTreeBalanceListener>` — `L` и `E` не
  участвовали ни в self type, ни в predicates. В текущем дереве это уже
  `impl<T> Default for CUtlRBTree<T, fn(&T,&T)->bool, CDefRBTreeBalanceListener>`
  (src/lib.rs:626): лишние параметры убраны, `L`/`E` зафиксированы в самом
  self type, семантика та же (Default только для дерева с fn-less и дефолтным
  листенером). В этом pass правка там не потребовалась — проверено
  `cargo build`/`cargo test` без E0207.
- Попутно починен дефект, блокировавший GREEN: `remove_rebalance_hole`
  всегда поднимал двойной чёрный к родителю, даже если родитель красный.
  По семантике `remove_rebalance` (цикл пока `elem != root && is_black(elem)`)
  красный родитель поглощает двойной чёрный и чернеет в конце — дальше идти
  нельзя. Из-за бага лишние sibling'ы красились в красный (red-red,
  `is_valid_paranoid=false`): падали `stress_insert_remove_invariants`
  (step 209) и `stress_remove_all_sorted` (после удаления 4). Фикс в обеих
  симметричных ветках: если `is_red(parent)` — выход из цикла с сохранением
  `x_node` (он чернеет в конце функции), иначе прежний подъём. Остальная
  логика не тронута.
- Итог: `cargo test` — **34 passed, 0 failed, 0 ignored**, doc-tests 0;
  `cargo build` чист, warnings нет.
