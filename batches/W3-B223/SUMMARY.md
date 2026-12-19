# W3-B223 — BaseModel.h → Rust (PASS 1)

Источник: `xash3d/mainui/model/BaseModel.h` (55 строк, только заголовок интерфейса, без .cpp).
Крейт: `w3_b223`, edition 2021, **ZERO deps**, один `src/lib.rs`. Файлы только писались; `cargo test` — центральный прогон оркестратора (в lib.rs тесты: 4).

## API

| C++ | Rust |
|---|---|
| `enum ECellType { CELL_TEXT=0, CELL_IMAGE_DEFAULT, CELL_IMAGE_ADDITIVE, CELL_IMAGE_TRANS, CELL_IMAGE_HOLES }` | `enum ECellType` (`#[repr(i32)]`, варианты `CellText..CellImageHoles`) + const-алиасы тех же имён `CELL_TEXT..CELL_IMAGE_HOLES`; `as_i32()` / `from_i32()->Option` |
| `class CMenuBaseModel` | `trait CMenuBaseModel` |
| `Update()=0` | `update(&mut self)` |
| `GetColumns() const=0` / `GetRows() const=0` | `get_columns(&self)->i32` / `get_rows(&self)->i32` |
| `GetCellText(line,column)=0` → `const char*` | `get_cell_text(&mut self,line:i32,column:i32)->Option<&str>` (NULL → `None`; non-const как в C++) |
| `OnDeleteEntry(line){}` / `OnActivateEntry(line){}` | `on_delete_entry` / `on_activate_entry` (`&mut self`, пустые дефолты) |
| `GetAlignmentForColumn(column) const { return QM_LEFT; }` | `get_alignment_for_column(&self)->u32`, дефолт `QM_LEFT` |
| `GetCellType(line,column){ return CELL_TEXT; }` | `get_cell_type(&mut self)->ECellType` (non-const как в C++) |
| `GetLineColor(line,&fillColor,&force) const { return false; }` | `get_line_color(&self,line,&mut u32,&mut bool)->bool`, дефолт `false`, out-параметры не трогает |
| `GetCellColors(line,column,&textColor,&force) const { return false; }` | `get_cell_colors(&self,&mut u32,&mut bool)->bool`, дефолт `false` |
| `IsCellTextWrapped(line,column){ return true; }` | `is_cell_text_wrapped(&mut self)->bool`, дефолт `true` (non-const как в C++) |
| `Sort(column,ascend){ return false; }` | `sort(&mut self,column:i32,ascend:bool)->bool`, дефолт `false` |

Трейт object-safe (проверяется тестом через `Box<dyn CMenuBaseModel>`), `int`→`i32`, `unsigned int`→`u32`.

## NEEDS

1. **DEDUP**: `ETextAlignment` / `QM_LEFT` (= `BIT(2)` = 4) — локальная копия из `mainui/Primitive.h` (в C++ тянется через `extdll_menu.h`). Полный набор: `QM_CENTER=0, QM_TOP=1, QM_BOTTOM=2, QM_LEFT=4, QM_RIGHT=8` + комбинации. При интеграции слить с центральным типом Primitive.h; метод трейта возвращает сырой `u32` точно как C++, поэтому менять сигнатуру не надо — заменить только определение константы.
2. **Наследники вне батча**: конкретные модели (`ServerBrowser`, `LoadGame`, списки карт/серверов и т.д.) — отдельные файлы; этот батч даёт только интерфейс. Потребитель (`controls/Table.cpp`) при интеграции должен принимать `&mut dyn CMenuBaseModel`.
3. **Отсутствующее в оригинале** (не портировано, как в C++): закомментированные `CELL_ITEM` и `GetCellItem()->CMenuBaseItem*`. Если понадобится — отдельный DEDUP-тип для item-ячейки.
4. **`GetCellText`**: `Option<&str>` привязан к `&mut self` — модель не может вернуть ссылку, «протухающую» после следующего вызова (в C++ возврат был указателем на внутренний буфер, и вызывающий обязан был забрать до следующего GetCellText/Update). Поведение потребителей (Table рисует сразу) совместимо.
5. Константность сохранена дословно: `get_cell_text`/`get_cell_type`/`is_cell_text_wrapped` — `&mut self` (в C++ non-const), остальные геттеры — `&self`. При интеграции наследников это может потребовать `&mut` там, где по смыслу хватило бы `&self` — менять только синхронно с C++-оригиналом.

## Итог

Портирована вся поверхность файла: 1 enum (5 значений), 1 трейт (4 обязательных + 8 методов с дефолтами из заголовка). Реализаций моделей в файле нет — .cpp отсутствует.
