# W3-B229 — vgui_support/utlrbtree.h → Rust (PASS 1)

Источник: `xash3d/vgui_support/utlrbtree.h` (1289 строк) — `CUtlRBTree<T, I = unsigned short>` с рантайм-указателем less-функции.
Крейт: `w3_b229`, edition 2021, **ZERO deps**, только `src/lib.rs` (1650 строк, из них тесты — 22 шт.).
Проверка: `cargo test` — debug **22 passed**, `cargo test --release` — **21 passed** (тест на debug-only `Assert(0)` в `SetLessFunc` в release не компилируется), 0 failed, без warning'ов.

> Примечание: на момент сдачи в каталоге лежал SUMMARY.md, не соответствующий диску
> (2071 строка / 26 тестов / API, которого нет в lib.rs). Заменён этим файлом по факту кода.

## API done (REAL)

| C++ | Rust | Примечание |
|---|---|---|
| `CDefOps<T>::LessFunc` (+ макрос `DefLessFunc`) | `CDefOps<T>::less_func` / `LessFunc`, свободная `default_less::<T: PartialOrd>` | специализаций для `char*` в Rust нет стабильно — см. ниже |
| `StringLessThan` / `CaselessStringLessThan` | `string_less_than` / `caseless_string_less_than` (`&&str`), + CamelCase-алиасы | strcmp = порядковое сравнение байт до первого NUL включительно; caseless — ASCII-fold, не locale `strcasecmp` |
| `SetDefLessFunc(tree)` | `set_def_less_func(&mut tree)` | ставит `default_less::<T>` через `set_less_func` (только если пуст) |
| `typedef bool (*LessFunc_t)(...)` | `type LessFunc<T> = fn(&T,&T)->bool` (+ алиас `LessFunc_t`) | только fn-указатели, без замыканий — как в оригинале |
| `CUtlRBTree(growSize=0, initSize=0, lessfunc=0)` | `new(i32, i32, Option<LessFunc<T>>)`; `with_less(fn)`, `with_default_less()` (`T: PartialOrd`), `without_less()`, `Default` (=без less) | grow/init — хинты ёмкости `Vec`, на `MaxElement` не влияют (он от `m_TotalElements`) |
| `Element(i)` const/nonconst, `operator[]` | `element` / `element_mut`, `Index`/`IndexMut` | const/nonconst overload в Rust разведён парой методов |
| `Root/Count/MaxElement` | `root` / `count` (`usize`) / `max_element` (+ `len/is_empty` удобство) | |
| `Parent/LeftChild/RightChild`, `IsLeftChild/IsRightChild/IsRoot/IsLeaf/IsValidIndex` | одноимённые snake_case + CamelCase-алиасы | sentinel-семантика сохранена (см. квирки) |
| `InvalidIndex()` = `(I)~0` | `invalid_index()` / `InvalidIndex()`, трейт `RbtreeIndex` для `u8/u16/u32/u64/usize` (`INVALID/ZERO/ONE/from_usize/to_usize/wrapping_add_one/sub_one`) | дефолт `I=u16`; signed-индексы в PASS 1 не поддержаны |
| `Depth(node)` / `Depth()` | `depth(node)` / `tree_depth()` | один и тот же overload-имя в Rust не выражается, `Depth(node)` — алиас второй формы |
| `SetLessFunc(f)` | `set_less_func(f)`: ставит только если пуст; второй вызов — `debug_assert` (аналог `Assert(0)`) | в release второй вызов молча игнорируется, старая функция остаётся |
| `NewNode()` | `new_node()` (`T: Default`): слот из free-list или новый, данные `T::default()`, links всегда `Invalid/RED` | в C++ links сбрасываются только под `_DEBUG`, в release — мусор до линковки |
| `Insert(const T&)` | `insert(T)` (без `Clone`/`Default`), `insert_ref(&T)` (`T: Clone`) | overload в Rust невозможен — разведены |
| `Insert(const T*, int)` | `insert_slice(&[T])` (`T: Clone`) + `InsertArray` | |
| `Find(search)` | `find(&T) -> I` | |
| `RemoveAt/Remove/RemoveAll` | `remove_at(I)` (Invalid — no-op), `remove(&T)->bool`, `remove_all()` (free-list `0→1→…`) | |
| `FreeNode(i)` | `free_node(i)`: данные destructed, `left=self`, `right=старый first_free`; дерево/`Count` не трогает, как в C++ | паника при Invalid/невалидном вместо `Assert`+UB |
| `First/Next/Prev/LastInorder`, `First/Next/Prev/LastPreorder`, `First/NextPostorder` | одноимённые snake_case + CamelCase-алиасы | `PrevPreorder` — stub 1-в-1 как в оригинале (ниже); бонус `inorder_indices()` |
| `Reinsert(elem)` | `reinsert(I)` = `Unlink`+`Link`, слот не меняется | |
| `IsValid()` | `is_valid()` — релизная (слабая) проверка оригинала; `is_valid_paranoid()` — блок `UTLTREE_PARANOID` | |
| protected-механика: `Links`, `SetParent/SetLeftChild/SetRightChild`, `LinkToParent`, `IsRed/IsBlack/Color/SetColor`, `RotateLeft/Right`, `InsertRebalance`, `RemoveRebalance`, `InsertAt`, `FindInsertionPosition`, `Unlink`, `Link` | перенесена 1-в-1 (rotate/rebalance/unlink — дословная трансляция, включая порядок присваиваний в `Unlink`) | в Rust — `pub` (нет наследников в PASS 1); `Links<I>`/`NodeColor` публичны, `Node` — private |
| `enum NodeColor_t {RED=0, BLACK=1}`, хранится в `m_Tag` | `enum NodeColor`, `from_tag/to_tag` | sentinel-tag = `BLACK` |

Ключевая семантика `Unlink` сохранена: преемник пересаживается **по идентичности
слота** (данные между слотами не копируются), ребаланс после удаления — только
при `x != Invalid && ycolor == BLACK`. Дубликаты идут вправо
(`less(insert,cur)` → влево, иначе вправо), `Find` возвращает первый равный на пути поиска.

## Квирки оригинала (сохранены, не «исправлены»)

- **Sentinel**: `s_Sentinel = {-1,-1,-1,1}` ⇒ `IsLeftChild(Invalid)==IsRightChild(Invalid)==true`,
  `IsLeaf(Invalid)==true`, `IsValidIndex(Invalid)==false`, `IsValidIndex(свободный)==false` (`left==self`).
- **БАГ `FirstPostorder`/`NextPostorder`**: в C++ `if (LeftChild(i))` — проверка индекса на
  ненулевость: левый ребёнок с индексом `0` «невидим», `InvalidIndex()=65535` — «видим».
  Повторён буквально (`left != I::ZERO`); тест `postorder_original_bug_left_child_zero`
  фиксирует: для вставок `1,2,3` первый постпорядок — значение `3`, а не `1`.
- **`PrevPreorder`**: `Assert(0); return InvalidIndex();` ⇒ `debug_assert!(false)` + `InvalidIndex` (stub ровно как в C++).
- **`IsValid()`** в обычной сборке почти ничего не проверяет (только root в диапазоне + без родителя при `Count>0`); полная проверка — отдельный `is_valid_paranoid()`.
- **Free-list наблюдаем**: `FreeNode` — голова списка; `RemoveAll` перестраивает `0,1,2,…`;
  повторное использование слотов в этом порядке видно по возвращаемым индексам (есть тесты).
- **Переполнение `I`**: счётчики заворачиваются (`wrapping_add/sub_one`, как `unsigned short` в C++) — для `u16` после 65535 слотов дерево портится как в оригинале; нужен `CUtlRBTree<T,u32>`.

## Отступления от C++ (честно, вместо UB)

- Нет less-функции: C++ — `Assert` в debug и вызов `NULL` в release; здесь `insert`/`find` всегда паникуют (`m_LessFunc is NULL`).
- `Element(Invalid/свободный/OOB)` — panic вместо чтения мусора; `IsValidIndex(OOB)` — `false` вместо UB; `Links` для OOB — panic с индексом.
- `SetColor(Invalid, BLACK)` — no-op (sentinel уже чёрный); `RED` на Invalid не пишется (в C++ это запись в `static const s_Sentinel`); сеттеры линков на Invalid паникуют (`Assert(i != InvalidIndex())`).
- `NewNode` всегда ставит links `Invalid/RED` и данные `T::default()` (в C++ в release links — мусор до `LinkToParent`).
- Данные при `insert` кладутся до линковки/ребаланса (в C++ — `CopyConstruct` после `LinkToParent`); наблюдаемо только при панике внутри ребаланса.
- `CUtlMemory` не портирован: хранение — `Vec<Node>` + free-list индексами; `Base()`/`ResetDbgInfo` аналога нет (сырые `Node_t*` везде заменены индексами `I`).
- Копия дерева запрещена как в C++ (нет `Clone`); `Count()` возвращает `usize`, внутри счётчики — `I`.

## NEEDS / DEDUP

- `vgui_support/utlmemory.h` (`CUtlMemory<Node_t>`): при интеграции слить с центральным портом `CUtlMemory`; здесь только `Vec` + своя free-list логика (она часть этого файла).
- `port.h` (`Assert`): заменён `debug_assert!`/panic'ами по месту; центральный `Assert`-макрос при слиянии не нужен.
- Потребители (`vgui_font` и т.п.): `m_CharCache.Find(...)` ляжет на `find(&entry)`; `SetDefLessFunc(tree)` — на `set_def_less_func` при `T: PartialOrd` или явный `set_less_func`.

## Проверка (PASS 1: локально прогнан)

Юнит-тесты в `src/lib.rs` (`#[cfg(test)]`, **22 теста**): пустое дерево + sentinel-квирки;
asc/desc/случайные вставки и удаления со сверкой с отсортированной моделью и
`is_valid_paranoid()` после операций; перемежающийся стресс insert/remove (500 шагов) vs модель;
дубликаты вправо; переиспользование слотов (`remove_at` → тот же индекс, `RemoveAll` → `0,1,2`);
`insert_slice`/`insert_ref`; строки `string_less_than`/`caseless_string_less_than`;
`set_def_less_func`; `new_node`/`free_node`; `reinsert` после смены ключа; `I=u32`;
CamelCase-алиасы; паники без less-функции и на второй `SetLessFunc` (debug); постпорядок
(простая цепочка + зафиксированный баг оригинала с left==0); preorder/inorder-цепочки против
обхода по публичным связям; глубина RB (n=100 → ≤14).
