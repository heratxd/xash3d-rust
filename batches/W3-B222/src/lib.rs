//! Порт `xash3d/mainui/model/BaseArrayModel.h` (25 строк) — `CMenuBaseArrayModel`.
//!
//! В C++ это абстрактный класс-наследник `CMenuBaseModel` (`model/BaseModel.h`)
//! с одним своим чистым virtual (`GetText`) и двумя `final override`:
//! `GetColumns()` всегда `1`, `GetCellText(line, col)` всегда `GetText(line)`.
//! В Rust это трейт [`CMenuBaseArrayModel`]: `get_text` обязателен,
//! `get_columns`/`get_cell_text` — provided-методы с финальной семантикой
//! (язык не умеет запретить переопределение default-метода трейта — см. NEEDS
//! в `SUMMARY.md`).
//!
//! Базовый интерфейс `CMenuBaseModel` из `BaseModel.h` включён в этот трейт
//! обязательным/дефолтным составом, а его самостоятельное dedup-зеркало
//! [`CMenuBaseModel`] лежит ниже с blanket-impl для всех `CMenuBaseArrayModel`:
//! потребители, ожидающие базовую модель (в C++ — указатель
//! `CMenuBaseModel*`), получают те же финальные `get_columns`/`get_cell_text`.

/// dedup: `Primitive.h:78` `QM_LEFT = BIT(2)` — дефолт
/// `CMenuBaseModel::GetAlignmentForColumn`.
pub const QM_LEFT: u32 = 1 << 2;

/// dedup: `BaseModel.h:20-28` `enum ECellType` (порядковые значения оригинала;
/// закомментированный `CELL_ITEM` не портируется).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum ECellType {
    /// `CELL_TEXT = 0`
    CellText = 0,
    /// `CELL_IMAGE_DEFAULT`
    CellImageDefault = 1,
    /// `CELL_IMAGE_ADDITIVE`
    CellImageAdditive = 2,
    /// `CELL_IMAGE_TRANS`
    CellImageTrans = 3,
    /// `CELL_IMAGE_HOLES`
    CellImageHoles = 4,
}

impl Default for ECellType {
    fn default() -> Self {
        ECellType::CellText
    }
}

/// dedup: `model/BaseModel.h` `class CMenuBaseModel` — локальный трейт-зеркало
/// базового интерфейса табличной модели. Обязательные методы — pure virtual
/// оригинала; остальные — с дефолтами оригинала. Реальные модели этот трейт
/// напрямую не реализуют: для них blanket-impl из [`CMenuBaseArrayModel`].
pub trait CMenuBaseModel {
    /// `Update()` (pure).
    fn update(&mut self);
    /// `GetColumns() const` (pure в базе; у array-моделей — final `1`).
    fn get_columns(&self) -> i32;
    /// `GetRows() const` (pure).
    fn get_rows(&self) -> i32;
    /// `GetCellText(line, column)` (pure в базе; у array-моделей — final
    /// делегирование в `GetText(line)`).
    fn get_cell_text(&self, line: i32, column: i32) -> &str;

    /// `OnDeleteEntry(line)` — пустой дефолт оригинала.
    fn on_delete_entry(&mut self, _line: i32) {}
    /// `OnActivateEntry(line)` — пустой дефолт оригинала.
    fn on_activate_entry(&mut self, _line: i32) {}
    /// `GetAlignmentForColumn(column) const` — дефолт `QM_LEFT`.
    fn get_alignment_for_column(&self, _column: i32) -> u32 {
        QM_LEFT
    }
    /// `GetCellType(line, column)` — дефолт `CELL_TEXT`.
    fn get_cell_type(&self, _line: i32, _column: i32) -> ECellType {
        ECellType::CellText
    }
    /// `GetLineColor(line, fillColor&, force&) const` — дефолт `false`
    /// (out-параметры не трогаются).
    fn get_line_color(&self, _line: i32, _fill_color: &mut u32, _force: &mut bool) -> bool {
        false
    }
    /// `GetCellColors(line, column, textColor&, force&) const` — дефолт `false`.
    fn get_cell_colors(
        &self,
        _line: i32,
        _column: i32,
        _text_color: &mut u32,
        _force: &mut bool,
    ) -> bool {
        false
    }
    /// `IsCellTextWrapped(line, column)` — дефолт `true`.
    fn is_cell_text_wrapped(&self, _line: i32, _column: i32) -> bool {
        true
    }
    /// `Sort(column, ascend)` — дефолт `false` (сортировка не поддерживается).
    fn sort(&mut self, _column: i32, _ascend: bool) -> bool {
        false
    }
}

/// Порт `class CMenuBaseArrayModel : public CMenuBaseModel` (BaseArrayModel.h:7-23).
///
/// Свой единственный обязательный метод оригинала — `GetText(line)`; плюс
/// унаследованные от базы обязательные `Update()`/`GetRows() const` (в Rust
/// состав базового интерфейса живёт прямо в этом трейте — см. док-модуль).
/// `get_columns` и `get_cell_text` — те самые `final override` оригинала:
/// одна колонка, текст ячейки не зависит от колонки.
pub trait CMenuBaseArrayModel {
    /// `GetText(line)` (pure в C++; `const char*` -> `&str`).
    fn get_text(&self, line: i32) -> &str;
    /// `Update()` (pure в `CMenuBaseModel`).
    fn update(&mut self);
    /// `GetRows() const` (pure в `CMenuBaseModel`).
    fn get_rows(&self) -> i32;

    /// final override: `GetColumns() const { return 1; }`.
    fn get_columns(&self) -> i32 {
        1
    }

    /// final override: `GetCellText(line, column) { return GetText(line); }`
    /// (колонка игнорируется, как безымянный параметр в оригинале).
    fn get_cell_text(&self, line: i32, _column: i32) -> &str {
        self.get_text(line)
    }

    // Унаследованные дефолты CMenuBaseModel (BaseModel.h:42-52) — дословно.

    /// `OnDeleteEntry(line)` — пустой.
    fn on_delete_entry(&mut self, _line: i32) {}
    /// `OnActivateEntry(line)` — пустой.
    fn on_activate_entry(&mut self, _line: i32) {}
    /// `GetAlignmentForColumn(column) const` — `QM_LEFT`.
    fn get_alignment_for_column(&self, _column: i32) -> u32 {
        QM_LEFT
    }
    /// `GetCellType(line, column)` — `CELL_TEXT`.
    fn get_cell_type(&self, _line: i32, _column: i32) -> ECellType {
        ECellType::CellText
    }
    /// `GetLineColor(line, fillColor&, force&) const` — `false`.
    fn get_line_color(&self, _line: i32, _fill_color: &mut u32, _force: &mut bool) -> bool {
        false
    }
    /// `GetCellColors(line, column, textColor&, force&) const` — `false`.
    fn get_cell_colors(
        &self,
        _line: i32,
        _column: i32,
        _text_color: &mut u32,
        _force: &mut bool,
    ) -> bool {
        false
    }
    /// `IsCellTextWrapped(line, column)` — `true`.
    fn is_cell_text_wrapped(&self, _line: i32, _column: i32) -> bool {
        true
    }
    /// `Sort(column, ascend)` — `false`.
    fn sort(&mut self, _column: i32, _ascend: bool) -> bool {
        false
    }
}

/// Blanket-impl: любая array-модель является базовой моделью. Именно через
/// `CMenuBaseModel` array-модели потребляются в C++ (наследование), поэтому
/// финальные `get_columns`/`get_cell_text` здесь форвардятся явно, а не
/// теряются. Реализовывать `CMenuBaseModel` вручную типам array-моделей не нужно.
impl<T: CMenuBaseArrayModel + ?Sized> CMenuBaseModel for T {
    fn update(&mut self) {
        <T as CMenuBaseArrayModel>::update(self)
    }
    fn get_columns(&self) -> i32 {
        <T as CMenuBaseArrayModel>::get_columns(self)
    }
    fn get_rows(&self) -> i32 {
        <T as CMenuBaseArrayModel>::get_rows(self)
    }
    fn get_cell_text(&self, line: i32, column: i32) -> &str {
        <T as CMenuBaseArrayModel>::get_cell_text(self, line, column)
    }
    fn on_delete_entry(&mut self, line: i32) {
        <T as CMenuBaseArrayModel>::on_delete_entry(self, line)
    }
    fn on_activate_entry(&mut self, line: i32) {
        <T as CMenuBaseArrayModel>::on_activate_entry(self, line)
    }
    fn get_alignment_for_column(&self, column: i32) -> u32 {
        <T as CMenuBaseArrayModel>::get_alignment_for_column(self, column)
    }
    fn get_cell_type(&self, line: i32, column: i32) -> ECellType {
        <T as CMenuBaseArrayModel>::get_cell_type(self, line, column)
    }
    fn get_line_color(&self, line: i32, fill_color: &mut u32, force: &mut bool) -> bool {
        <T as CMenuBaseArrayModel>::get_line_color(self, line, fill_color, force)
    }
    fn get_cell_colors(
        &self,
        line: i32,
        column: i32,
        text_color: &mut u32,
        force: &mut bool,
    ) -> bool {
        <T as CMenuBaseArrayModel>::get_cell_colors(self, line, column, text_color, force)
    }
    fn is_cell_text_wrapped(&self, line: i32, column: i32) -> bool {
        <T as CMenuBaseArrayModel>::is_cell_text_wrapped(self, line, column)
    }
    fn sort(&mut self, column: i32, ascend: bool) -> bool {
        <T as CMenuBaseArrayModel>::sort(self, column, ascend)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Демо-модель только для тестов: в C++ `CMenuBaseArrayModel` абстрактен
    /// и сам по себе не инстанцируется. Выход за границы -> `""` (решение
    /// конкретной подкласс-модели, не базового класса).
    struct DemoModel {
        rows: Vec<&'static str>,
        updated: bool,
    }

    impl DemoModel {
        fn new() -> Self {
            Self {
                rows: vec!["alpha", "beta"],
                updated: false,
            }
        }
    }

    impl CMenuBaseArrayModel for DemoModel {
        fn get_text(&self, line: i32) -> &str {
            if line < 0 || line as usize >= self.rows.len() {
                return "";
            }
            self.rows[line as usize]
        }
        fn update(&mut self) {
            self.updated = true;
        }
        fn get_rows(&self) -> i32 {
            self.rows.len() as i32
        }
    }

    #[test]
    fn final_columns_is_always_one() {
        let m = DemoModel::new();
        let a: &dyn CMenuBaseArrayModel = &m;
        assert_eq!(a.get_columns(), 1);
        assert_eq!(a.get_rows(), 2);
    }

    #[test]
    fn final_cell_text_ignores_column() {
        let m = DemoModel::new();
        let a: &dyn CMenuBaseArrayModel = &m;
        assert_eq!(a.get_cell_text(0, 0), "alpha");
        assert_eq!(a.get_cell_text(1, 0), "beta");
        assert_eq!(a.get_cell_text(1, 99), a.get_text(1));
        assert_eq!(a.get_cell_text(1, -1), "beta");
    }

    #[test]
    fn base_model_view_preserves_final_methods() {
        // Потребитель через CMenuBaseModel (как CMenuBaseModel* в C++) видит
        // те же финальные GetColumns/GetCellText — через blanket-impl.
        let m = DemoModel::new();
        let b: &dyn CMenuBaseModel = &m;
        assert_eq!(b.get_columns(), 1);
        assert_eq!(b.get_cell_text(1, 7), "beta");
        assert_eq!(b.get_rows(), 2);
    }

    #[test]
    fn inherited_defaults_match_base_model_h() {
        let mut m = DemoModel::new();
        let b: &mut dyn CMenuBaseModel = &mut m;
        assert_eq!(b.get_alignment_for_column(0), QM_LEFT);
        assert_eq!(b.get_cell_type(0, 0), ECellType::CellText);
        assert!(b.is_cell_text_wrapped(2, 3));
        assert!(!b.sort(0, true));
        b.on_delete_entry(0);
        b.on_activate_entry(1);

        let mut fill = 123u32;
        let mut force = true;
        assert!(!b.get_line_color(0, &mut fill, &mut force));
        assert_eq!((fill, force), (123, true));
        let mut text_color = 456u32;
        assert!(!b.get_cell_colors(0, 0, &mut text_color, &mut force));
        assert_eq!((text_color, force), (456, true));

        b.update();
        assert!(m.updated);
    }

    #[test]
    fn dedup_const_and_enum_values() {
        assert_eq!(QM_LEFT, 1 << 2);
        assert_eq!(ECellType::CellText as i32, 0);
        assert_eq!(ECellType::CellImageDefault as i32, 1);
        assert_eq!(ECellType::CellImageAdditive as i32, 2);
        assert_eq!(ECellType::CellImageTrans as i32, 3);
        assert_eq!(ECellType::CellImageHoles as i32, 4);
        assert_eq!(ECellType::default(), ECellType::CellText);
    }
}
