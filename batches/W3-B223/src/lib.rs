//! PASS 1 port of `xash3d/mainui/model/BaseModel.h` (55 lines):
//! base model interface for the simple MVC menu widgets.
//!
//! C++ `CMenuBaseModel` becomes the Rust trait [`CMenuBaseModel`]:
//! required methods (`update`, `get_columns`, `get_rows`,
//! `get_cell_text`) have no default; customization/sorting hooks keep
//! their header defaults. Const-ness of the C++ signatures is preserved
//! (`&self` vs `&mut self`).
//!
//! `GetCellText` returned `const char *` (NULL allowed) -> `Option<&str>`.
//! `GetLineColor` / `GetCellColors` out-params (`unsigned int &`,
//! `bool &`) become `&mut u32` / `&mut bool`.
//!
//! DEDUP (local stub, merge with the central type on integration):
//! `QM_LEFT` / [`ETextAlignment`] — from `mainui/Primitive.h`
//! (`enum ETextAlignment`, reached via `extdll_menu.h` in C++).
//! The commented-out C++ member `GetCellItem` and enum value
//! `CELL_ITEM` are absent in the original and stay absent here.

#![allow(dead_code)]

// ============================== DEDUP: Primitive.h ==============================

/// DEDUP: `ETextAlignment` from `mainui/Primitive.h` (`BIT(n) = 1 << n`).
/// The C++ trait returns a plain `unsigned int`, so implementors return
/// `ETextAlignment::QmLeft as u32` (or the [`QM_LEFT`] const) directly.
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ETextAlignment {
    QmCenter = 0,
    QmTop = 1 << 0,
    QmBottom = 1 << 1,
    QmLeft = 1 << 2,
    QmRight = 1 << 3,
    QmTopLeft = (1 << 0) | (1 << 2),
    QmTopRight = (1 << 0) | (1 << 3),
    QmBottomLeft = (1 << 1) | (1 << 2),
    QmBottomRight = (1 << 1) | (1 << 3),
}

/// DEDUP: `QM_LEFT = BIT(2)` — default column alignment in C++.
pub const QM_LEFT: u32 = ETextAlignment::QmLeft as u32;

// ============================== ECellType (this file) ==============================

/// C++ `enum ECellType` (plain enum, values are sequential from 0;
/// `CELL_ITEM` was commented out in the header).
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ECellType {
    CellText = 0,
    CellImageDefault,
    CellImageAdditive,
    CellImageTrans,
    CellImageHoles,
}

/// C-name aliases, mirroring the C++ enumerators exactly.
pub const CELL_TEXT: ECellType = ECellType::CellText;
pub const CELL_IMAGE_DEFAULT: ECellType = ECellType::CellImageDefault;
pub const CELL_IMAGE_ADDITIVE: ECellType = ECellType::CellImageAdditive;
pub const CELL_IMAGE_TRANS: ECellType = ECellType::CellImageTrans;
pub const CELL_IMAGE_HOLES: ECellType = ECellType::CellImageHoles;

impl ECellType {
    pub fn as_i32(self) -> i32 {
        self as i32
    }

    /// Unknown values map to `None` (the C++ enum had no such check;
    /// callers switching on a raw `int` got the fallthrough).
    pub fn from_i32(v: i32) -> Option<Self> {
        match v {
            0 => Some(ECellType::CellText),
            1 => Some(ECellType::CellImageDefault),
            2 => Some(ECellType::CellImageAdditive),
            3 => Some(ECellType::CellImageTrans),
            4 => Some(ECellType::CellImageHoles),
            _ => None,
        }
    }
}

// ============================== CMenuBaseModel (this file) ==============================

/// C++ `class CMenuBaseModel`: every menu model must implement the
/// first four methods; the rest have the header defaults.
pub trait CMenuBaseModel {
    // ---- every model must implement these methods ----

    /// C++ `virtual void Update() = 0;`
    fn update(&mut self);

    /// C++ `virtual int GetColumns() const = 0;`
    fn get_columns(&self) -> i32;

    /// C++ `virtual int GetRows() const = 0;`
    fn get_rows(&self) -> i32;

    /// C++ `virtual const char *GetCellText( int line, int column ) = 0;`
    /// (non-const in C++; NULL becomes `None`).
    fn get_cell_text(&mut self, line: i32, column: i32) -> Option<&str>;

    // ---- customization (defaults from the header) ----

    /// C++ `virtual void OnDeleteEntry( int line ) { }`
    fn on_delete_entry(&mut self, _line: i32) {}

    /// C++ `virtual void OnActivateEntry( int line ) { }`
    fn on_activate_entry(&mut self, _line: i32) {}

    /// C++ `virtual unsigned int GetAlignmentForColumn( int column ) const
    /// { return QM_LEFT; }`
    fn get_alignment_for_column(&self, _column: i32) -> u32 {
        QM_LEFT
    }

    /// C++ `virtual ECellType GetCellType( int line, int column )
    /// { return CELL_TEXT; }` (non-const in C++).
    fn get_cell_type(&mut self, _line: i32, _column: i32) -> ECellType {
        CELL_TEXT
    }

    /// C++ `virtual bool GetLineColor( int line, unsigned int &fillColor,
    /// bool &force ) const { return false; }`
    /// `false` = no per-line color; out-params are left untouched.
    fn get_line_color(&self, _line: i32, _fill_color: &mut u32, _force: &mut bool) -> bool {
        false
    }

    /// C++ `virtual bool GetCellColors( int line, int column,
    /// unsigned int &textColor, bool &force ) const { return false; }`
    fn get_cell_colors(
        &self,
        _line: i32,
        _column: i32,
        _text_color: &mut u32,
        _force: &mut bool,
    ) -> bool {
        false
    }

    /// C++ `virtual bool IsCellTextWrapped( int line, int column )
    /// { return true; }` (non-const in C++).
    fn is_cell_text_wrapped(&mut self, _line: i32, _column: i32) -> bool {
        true
    }

    // ---- sorting ----

    /// C++ `virtual bool Sort( int column, bool ascend ) { return false; }`
    /// (`false` means no sorting support for column).
    fn sort(&mut self, _column: i32, _ascend: bool) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Minimal model: only the four required methods.
    struct Dummy {
        cells: Vec<Vec<&'static str>>,
        updates: i32,
        deleted: Vec<i32>,
        activated: Vec<i32>,
    }

    impl Dummy {
        fn new() -> Self {
            Dummy {
                cells: vec![vec!["a", "b"], vec!["c", "d"]],
                updates: 0,
                deleted: Vec::new(),
                activated: Vec::new(),
            }
        }
    }

    impl CMenuBaseModel for Dummy {
        fn update(&mut self) {
            self.updates += 1;
        }
        fn get_columns(&self) -> i32 {
            self.cells.first().map_or(0, |row| row.len() as i32)
        }
        fn get_rows(&self) -> i32 {
            self.cells.len() as i32
        }
        fn get_cell_text(&mut self, line: i32, column: i32) -> Option<&str> {
            self.cells
                .get(line as usize)
                .and_then(|row| row.get(column as usize))
                .copied()
        }
        fn on_delete_entry(&mut self, line: i32) {
            self.deleted.push(line);
        }
        fn on_activate_entry(&mut self, line: i32) {
            self.activated.push(line);
        }
    }

    #[test]
    fn required_methods() {
        let mut m = Dummy::new();
        m.update();
        assert_eq!(m.updates, 1);
        assert_eq!(m.get_columns(), 2);
        assert_eq!(m.get_rows(), 2);
        assert_eq!(m.get_cell_text(1, 0), Some("c"));
        assert_eq!(m.get_cell_text(0, 5), None);
        assert_eq!(m.get_cell_text(9, 0), None);
        m.on_delete_entry(1);
        m.on_activate_entry(0);
        assert_eq!(m.deleted, vec![1]);
        assert_eq!(m.activated, vec![0]);
    }

    #[test]
    fn header_defaults() {
        let mut m = Dummy::new();
        assert_eq!(m.get_alignment_for_column(0), QM_LEFT);
        assert_eq!(m.get_alignment_for_column(3), 1 << 2);
        assert_eq!(m.get_cell_type(0, 0), CELL_TEXT);
        assert!(m.is_cell_text_wrapped(0, 0));
        assert!(!m.sort(0, true));
        assert!(!m.sort(1, false));

        let mut fill = 0xDEAD_BEEFu32;
        let mut force = true;
        assert!(!m.get_line_color(0, &mut fill, &mut force));
        assert_eq!((fill, force), (0xDEAD_BEEF, true)); // untouched on false

        let mut text = 7u32;
        let mut force2 = false;
        assert!(!m.get_cell_colors(0, 0, &mut text, &mut force2));
        assert_eq!((text, force2), (7, false));
    }

    #[test]
    fn cell_type_values() {
        assert_eq!(CELL_TEXT.as_i32(), 0);
        assert_eq!(CELL_IMAGE_DEFAULT.as_i32(), 1);
        assert_eq!(CELL_IMAGE_ADDITIVE.as_i32(), 2);
        assert_eq!(CELL_IMAGE_TRANS.as_i32(), 3);
        assert_eq!(CELL_IMAGE_HOLES.as_i32(), 4);
        assert_eq!(ECellType::from_i32(0), Some(CELL_TEXT));
        assert_eq!(ECellType::from_i32(4), Some(CELL_IMAGE_HOLES));
        assert_eq!(ECellType::from_i32(5), None);
        assert_eq!(ECellType::from_i32(-1), None);
        assert_eq!(QM_LEFT, 4);
        assert_eq!(ETextAlignment::QmTopLeft as u32, (1 << 0) | (1 << 2));
    }

    /// Overrides are picked up through the trait (object-safe check too).
    struct Custom;
    impl CMenuBaseModel for Custom {
        fn update(&mut self) {}
        fn get_columns(&self) -> i32 {
            1
        }
        fn get_rows(&self) -> i32 {
            1
        }
        fn get_cell_text(&mut self, _line: i32, _column: i32) -> Option<&str> {
            Some("x")
        }
        fn get_alignment_for_column(&self, _column: i32) -> u32 {
            ETextAlignment::QmRight as u32
        }
        fn sort(&mut self, column: i32, _ascend: bool) -> bool {
            column == 0
        }
    }

    #[test]
    fn overrides_and_trait_object() {
        let mut m: Box<dyn CMenuBaseModel> = Box::new(Custom);
        assert_eq!(m.get_alignment_for_column(0), ETextAlignment::QmRight as u32);
        assert!(m.sort(0, false));
        assert!(!m.sort(1, false));
        assert_eq!(m.get_cell_text(0, 0), Some("x"));
    }
}
