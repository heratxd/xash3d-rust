# W3-B222 — BaseArrayModel.h -> Rust

Источник: `xash3d/mainui/model/BaseArrayModel.h` (25 строк).
Крейт: `batches/W3-B222/` (`w3_b222`, edition 2021, zero deps, `src/lib.rs`).

## API done (дословно из C++)

- `CMenuBaseArrayModel` (трейт) — порт `class CMenuBaseArrayModel : public CMenuBaseModel`:
  - `get_text(&self, line: i32) -> &str` — pure `GetText(int)` (`const char*` -> `&str`); единственный собственный обязательный метод оригинала.
  - `get_columns(&self) -> i32 { 1 }` — final override `GetColumns()`.
  - `get_cell_text(&self, line, _column) -> &str { self.get_text(line) }` — final override `GetCellText(int, int)`; колонка игнорируется, как безымянный параметр в оригинале.
  - Унаследованные от базы: обязательные `update()` / `get_rows()` и дефолты `on_delete_entry` / `on_activate_entry` (пустые), `get_alignment_for_column` (`QM_LEFT`), `get_cell_type` (`CELL_TEXT`), `get_line_color` / `get_cell_colors` (`false`, out-параметры не трогаются), `is_cell_text_wrapped` (`true`), `sort` (`false`).
- Собственных полей/ctor в оригинале нет (абстрактный класс) — в Rust это чистый трейт, инстанцирование только через конкретную модель (в тестах — demo-struct).

## API stub (dedup, локально в этом файле — НЕ настоящие кросс-крейтовые типы)

Помечены `dedup` в коде: трейт `CMenuBaseModel` (полное зеркало `model/BaseModel.h`: pure `update`/`get_columns`/`get_rows`/`get_cell_text` + все customization/sort дефолты), enum `ECellType` (`CELL_TEXT..CELL_IMAGE_HOLES`, repr i32), константа `QM_LEFT` (`Primitive.h:78`, BIT(2)).
Blanket-impl `CMenuBaseModel for T: CMenuBaseArrayModel` форвардит все методы явно — тип реализует только `CMenuBaseArrayModel`, а потребители через `CMenuBaseModel` (в C++ — наследование/`CMenuBaseModel*`) получают финальные `get_columns`/`get_cell_text`.

## NEEDS (на дедуп у оркестратора)

- Свести `CMenuBaseModel`/`ECellType`/`QM_LEFT` с соседними крейтами, где те же типы уже задублированы локально (напр. `TableModel` в W3-B165, `BaseArrayModel` в W3-B163): оставить один канонический `CMenuBaseModel`.
- Наследование vs слияние: Rust-трейт-наследник не может переопределить default-методы супертрейта как final (нужна specialization), поэтому состав базы продублирован в `CMenuBaseArrayModel`, а связь восстановлена blanket-impl. При дедупе решить финальную форму: супертрейт + blanket (текущая) или один merged-трейт (как в W3-B163); заодно зафиксировать, что переопределение `get_columns`/`get_cell_text` в Rust никак не запретить.
- Вызовы методов при импорте обоих трейтов неоднозначны (методы есть в обоих) — потребителям нужен квалификатор или trait-object; при слиянии в один трейт проблема уходит.
- `const char*` -> `&str`: владение/время жизни текста строки определяет конкретная подкласс-модель (`CStringArrayModel` и т.п., вне этого файла); nullptr-строки в C++ здесь не моделируются.

## Counts

- Файлов: 3 (Cargo.toml, src/lib.rs, SUMMARY.md)
- Публичных API: 2 трейта (`CMenuBaseArrayModel`: 3 обязательных + 2 финальных + 8 дефолтов; `CMenuBaseModel`: 4 обязательных + 8 дефолтов) + blanket-impl + enum `ECellType` (5 вариантов) + константа `QM_LEFT`
- Тестов: 5 (`#[cfg(test)]` в lib.rs)
- dedup-типов: 3 (CMenuBaseModel, ECellType, QM_LEFT)
- Зависимостей crate: 0
