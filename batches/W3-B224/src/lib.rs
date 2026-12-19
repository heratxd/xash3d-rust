//! Порт `xash3d/mainui/model/StringArrayModel.h` — `CStringArrayModel`.
//!
//! Модель списка строк поверх либо массива указателей (`const char **`), либо
//! плоского буфера фиксированных строк (`const char *` + stride). Наследник
//! `CMenuBaseArrayModel` (`model/BaseArrayModel.h`): одна колонка, текст ячейки
//! делегируется в `GetText`.
//!
//! Отличия от C++ только там, где оригинал выходит за пределы определённого
//! поведения (см. `get_text` и SUMMARY.md): проверка индекса `line > m_iCount`
//! (не `>=`) сохранена дословно, чтение за границей массива/буфера в Rust
//! даёт `""` вместо UB.

// ---------------------------------------------------------------------------
// dedup: локальные заглушки зависимостей (помечены `dedup`).
// Реальные типы при слиянии в общий крейт берутся оттуда:
//   - `ConPrintf`      — `EngFuncs::Con_Printf` (extdll_menu.h);
//   - `MenuBaseArrayModel` — `model/BaseArrayModel.h` поверх
//     `model/BaseModel.h` (`CMenuBaseModel`): чистые виртуалки
//     Update/GetColumns/GetRows/GetCellText сведены здесь в один трейт с
//     дефолтами финальных методов BaseArrayModel (GetColumns == 1,
//     GetCellText делегирует GetText). Прочие виртуалки BaseModel
//     (OnDeleteEntry/OnActivateEntry/GetAlignmentForColumn/GetCellType/
//     GetLineColor/GetCellColors/IsCellTextWrapped/Sort) этому файлу не нужны.
// ---------------------------------------------------------------------------

/// dedup: `EngFuncs::Con_Printf`.
pub trait ConPrintf {
    fn con_printf(&mut self, msg: &str);
}

/// dedup: консоль в stderr — удобный дефолт, когда вызов идёт без хоста.
pub struct StderrConsole;

impl ConPrintf for StderrConsole {
    fn con_printf(&mut self, msg: &str) {
        eprint!("{}", msg);
    }
}

/// dedup: `CMenuBaseArrayModel` (`model/BaseArrayModel.h`) + нужная часть
/// `CMenuBaseModel` (`model/BaseModel.h`).
///
/// В C++ `Update()` — чистая виртуалка базы, а `CStringArrayModel`
/// переопределяет её пустым телом; здесь пустой дефолт стоит в трейте,
/// наследники, которым нужно обновление (CFileListModel и т.п.), переопределяют.
/// `get_columns`/`get_cell_text` — `final` в C++.
pub trait MenuBaseArrayModel {
    /// `CMenuBaseModel::Update` (для CStringArrayModel — пустой).
    fn update(&mut self) {}
    /// `CMenuBaseBaseArrayModel::GetText` — чистая виртуалка базы.
    fn get_text(&self, line: i32, console: &mut dyn ConPrintf) -> &str;
    /// `CMenuBaseModel::GetRows`.
    fn get_rows(&self) -> i32;
    /// `CMenuBaseArrayModel::GetColumns` — final, всегда 1.
    fn get_columns(&self) -> i32 {
        1
    }
    /// `CMenuBaseArrayModel::GetCellText` — final, делегирует `get_text`.
    fn get_cell_text(&self, line: i32, _column: i32, console: &mut dyn ConPrintf) -> &str {
        self.get_text(line, console)
    }
}

// ---------------------------------------------------------------------------
// StringArrayModel.h — тело порта
// ---------------------------------------------------------------------------

/// Зеркало union `m_u` из C++: либо массив указателей, либо плоский буфер.
///
/// В C++ члены union взаимно исключают друг друга, выбор при чтении делается
/// по `m_iOffset != 0`, а не по конструктору: буфер из второго конструктора
/// с `offset == 0` дальше читался бы как массив указателей (type-punning,
/// на практике не встречается — все вызовы передают stride 95/CS_SIZE/
/// sizeof(элемента)). В Rust ветвление идёт по варианту enum — расхождение
/// видно только на этом вырожденном входе.
pub enum StringArrayStorage<'a> {
    /// `const char **m_pArrayOfPtrs` — массив указателей на строки.
    ArrayOfPtrs(&'a [&'a str]),
    /// `const char *m_pArrayOfChars` — плоский буфер, строка `line`
    /// начинается по смещению `m_iOffset * line` и идёт до первого NUL.
    ArrayOfChars(&'a [u8]),
}

/// `CStringArrayModel : public CMenuBaseArrayModel`.
pub struct CStringArrayModel<'a> {
    storage: StringArrayStorage<'a>,
    /// `protected int m_iCount` в C++.
    count: i32,
    /// `private int m_iOffset` в C++ (stride плоского буфера; 0 у конструктора указателей).
    offset: i32,
}

impl<'a> CStringArrayModel<'a> {
    /// `CStringArrayModel(const char **ptr, int count)`:
    /// `m_pArrayOfPtrs = ptr; m_iCount = count; m_iOffset = 0;`
    ///
    /// `count` не обязан равняться длине среза (в C++ это просто число строк,
    /// читаемых из массива указателей); чтение за срезом здесь даёт `""`.
    pub fn from_ptrs(ptr: &'a [&'a str], count: i32) -> Self {
        Self {
            storage: StringArrayStorage::ArrayOfPtrs(ptr),
            count,
            offset: 0,
        }
    }

    /// `CStringArrayModel(const char *str, int offset, int count)`:
    /// `m_pArrayOfChars = str; m_iOffset = offset; m_iCount = count;`
    pub fn from_chars(bytes: &'a [u8], offset: i32, count: i32) -> Self {
        Self {
            storage: StringArrayStorage::ArrayOfChars(bytes),
            count,
            offset,
        }
    }

    /// `void Update() { }` — по умолчанию обновлять нечего.
    pub fn update(&mut self) {}

    /// `int GetRows() const { return m_iCount; }`
    pub fn get_rows(&self) -> i32 {
        self.count
    }

    /// `const char *GetText(int line)`.
    ///
    /// Условие и сообщение — дословно как в C++:
    /// `line < 0 || line > m_iCount` → `Con_Printf("StringArrayModel: wrong
    /// index %d of %d\n", line, m_iCount)` и `""`.
    ///
    /// NB (баг оригинала, сохранён): `line == m_iCount` проверку проходит.
    /// В указательном режиме C++ читает `ptr[count]` за границей массива;
    /// здесь — `ptrs.get(line)`, т.е. если в срезе элемент есть, он и
    /// вернётся (как прочитала бы память в C++), если нет — `""` без печати.
    /// В плоском режиме C++ возвращает указатель на строку `count` за
    /// пределами объявленного количества; здесь та же строка, если байты
    /// буфера на неё тянутся.
    pub fn get_text(&self, line: i32, console: &mut dyn ConPrintf) -> &str {
        if line < 0 || line > self.count {
            console.con_printf(&format!(
                "StringArrayModel: wrong index {} of {}\n",
                line, self.count
            ));
            return "";
        }
        match &self.storage {
            StringArrayStorage::ArrayOfPtrs(ptrs) => ptrs.get(line as usize).copied().unwrap_or(""),
            StringArrayStorage::ArrayOfChars(bytes) => {
                // В C++: `m_pArrayOfChars + m_iOffset * line` (int-арифметика).
                // Здесь произведение — в i64, выход за буфер даёт "" (в C++ — UB).
                let start = self.offset as i64 * line as i64;
                if start < 0 || start as usize >= bytes.len() {
                    // start == len в C++ — указатель на терминатор за концом;
                    // пустая строка — то же наблюдаемое поведение.
                    return "";
                }
                let slice = &bytes[start as usize..];
                let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
                // В C++ байты уходят потребителю как есть; здесь не-UTF8 → "".
                std::str::from_utf8(&slice[..end]).unwrap_or("")
            }
        }
    }

    /// `GetText` с консолью по умолчанию (stderr) — аналог вызова без хоста.
    pub fn get_text_default(&self, line: i32) -> &str {
        let mut console = StderrConsole;
        self.get_text(line, &mut console)
    }
}

impl MenuBaseArrayModel for CStringArrayModel<'_> {
    fn update(&mut self) {
        // CStringArrayModel::Update в C++ пустой; наследники переопределяют.
    }

    fn get_text(&self, line: i32, console: &mut dyn ConPrintf) -> &str {
        CStringArrayModel::get_text(self, line, console)
    }

    fn get_rows(&self) -> i32 {
        self.count
    }
    // get_columns / get_cell_text — дефолты трейта (final в C++).
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct RecordingConsole {
        msgs: Vec<String>,
    }

    impl ConPrintf for RecordingConsole {
        fn con_printf(&mut self, msg: &str) {
            self.msgs.push(msg.to_string());
        }
    }

    #[test]
    fn ptrs_mode_rows_and_text() {
        let model = CStringArrayModel::from_ptrs(&["Disabled", "Balance", "Quality"], 3);
        let mut con = RecordingConsole::default();
        assert_eq!(model.get_rows(), 3);
        assert_eq!(MenuBaseArrayModel::get_rows(&model), 3);
        assert_eq!(model.get_text(0, &mut con), "Disabled");
        assert_eq!(model.get_text(1, &mut con), "Balance");
        assert_eq!(model.get_text(2, &mut con), "Quality");
        assert!(con.msgs.is_empty());
    }

    #[test]
    fn ptrs_mode_base_array_contract() {
        let model = CStringArrayModel::from_ptrs(&["a", "b"], 2);
        let mut con = RecordingConsole::default();
        // GetColumns() final == 1; GetCellText(line, col) final делегирует GetText.
        assert_eq!(model.get_columns(), 1);
        assert_eq!(model.get_cell_text(1, 0, &mut con), "b");
        assert_eq!(model.get_cell_text(0, 7, &mut con), "a");
    }

    #[test]
    fn wrong_index_prints_and_returns_empty() {
        let model = CStringArrayModel::from_ptrs(&["a", "b", "c"], 3);
        let mut con = RecordingConsole::default();
        assert_eq!(model.get_text(-1, &mut con), "");
        assert_eq!(model.get_text(4, &mut con), "");
        assert_eq!(
            con.msgs,
            [
                "StringArrayModel: wrong index -1 of 3\n".to_string(),
                "StringArrayModel: wrong index 4 of 3\n".to_string(),
            ]
        );
    }

    #[test]
    fn line_eq_count_passes_check_faithful_to_cpp_bug() {
        // C++: `line > m_iCount` пропускает line == count без печати.
        // Срез из 3 при count=2: элемент [2] существует — вернётся он (как
        // прочитала бы память за объявленным количеством в C++).
        let model = CStringArrayModel::from_ptrs(&["a", "b", "c"], 2);
        let mut con = RecordingConsole::default();
        assert_eq!(model.get_text(2, &mut con), "c");
        assert!(con.msgs.is_empty());

        // line == count == длина среза: в C++ чтение за границей (UB),
        // здесь безопасный "" и по-прежнему без печати.
        let model = CStringArrayModel::from_ptrs(&["a", "b", "c"], 3);
        assert_eq!(model.get_text(3, &mut con), "");
        assert!(con.msgs.is_empty());
    }

    #[test]
    fn chars_mode_stride_rows() {
        // Плоский буфер char[4][3]: "aa", "bb", "cc", "dd"; объявлено count=3.
        let buf = b"aa\0bb\0cc\0dd\0";
        let model = CStringArrayModel::from_chars(buf, 3, 3);
        let mut con = RecordingConsole::default();
        assert_eq!(model.get_rows(), 3);
        assert_eq!(model.get_text(0, &mut con), "aa");
        assert_eq!(model.get_text(1, &mut con), "bb");
        assert_eq!(model.get_text(2, &mut con), "cc");
        // line == count проходит проверку и возвращает 4-ю строку буфера.
        assert_eq!(model.get_text(3, &mut con), "dd");
        assert!(con.msgs.is_empty());
    }

    #[test]
    fn chars_mode_row_without_nul_runs_to_buffer_end() {
        let buf = b"aa\0bb\0cc";
        let model = CStringArrayModel::from_chars(buf, 3, 3);
        let mut con = RecordingConsole::default();
        assert_eq!(model.get_text(2, &mut con), "cc");
        assert!(con.msgs.is_empty());
    }

    #[test]
    fn chars_mode_out_of_buffer_and_negative_offset_are_empty() {
        let model = CStringArrayModel::from_chars(b"aa\0", 3, 5);
        let mut con = RecordingConsole::default();
        // line 1..=5 проходят проверку (<= count), но смещение за буфером.
        assert_eq!(model.get_text(1, &mut con), "");
        assert_eq!(model.get_text(5, &mut con), "");

        let model = CStringArrayModel::from_chars(b"aa\0bb\0", -3, 2);
        assert_eq!(model.get_text(1, &mut con), "");
        assert!(con.msgs.is_empty());
    }

    #[test]
    fn chars_mode_wrong_index_still_prints() {
        let model = CStringArrayModel::from_chars(b"aa\0bb\0", 3, 2);
        let mut con = RecordingConsole::default();
        assert_eq!(model.get_text(3, &mut con), "");
        assert_eq!(con.msgs, ["StringArrayModel: wrong index 3 of 2\n".to_string()]);
    }

    #[test]
    fn update_is_noop() {
        let mut model = CStringArrayModel::from_ptrs(&["a"], 1);
        model.update();
        MenuBaseArrayModel::update(&mut model);
        assert_eq!(model.get_rows(), 1);
        assert_eq!(model.get_text_default(0), "a");
    }
}
