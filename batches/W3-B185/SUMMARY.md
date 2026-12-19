# W3-B185 — FileDialog.cpp → Rust (PASS 1)

Источник: `xash3d/mainui/menus/FileDialog.cpp` (163 строки) →
`batches/W3-B185/src/lib.rs` (пакет `w3_b185`, edition 2021, ноль зависимостей).

## API done (реальная логика, не стабы)

- [`UiFileDialogGlobal`] — порт `uiFileDialogGlobal_t` из `BaseMenu.h`:
  `patterns[32][256]`, `npatterns`, `result[256]` (байт-массивы, запись через
  [`q_strncpy`] — семантика `mainui/Utils.h`), `valid`, `callback: Option<Box<dyn FnMut(bool)>>`,
  `preview`; хелперы `pattern/set_pattern/set_patterns/result_string/set_callback`.
- [`FileListModel::update`] — `CFileListModel::Update`: цикл по паттернам,
  `get_files_list(pattern, true)` (TRUE как в C), копирование по 94 байта в слот,
  `count = i`. Квирк сохранён: `break` при `i >= UI_MAXGAMES` — только внутренний
  цикл, остальные паттерны всё равно запрашиваются у движка; слоты за count не чистятся.
- [`FileListModel::get_text`] — `CStringArrayModel::GetText` вместе с off-by-one:
  проверка `line < 0 || line > count`, т.е. `line == count` отдаёт содержимое
  (свежее пустое либо устаревшее) вместо "". Начальный `count = UI_MAXGAMES` как в конструкторе C.
- [`Preview::draw`] — `CPreview::Draw` дословно: рамка `0xFFC0C0C0` с полем 2px,
  фон `0xFF808080`, `pic_set(image,255,255,255,255)`, `pic_draw_trans(pos,size)`.
- [`CMenuFileDialog::apply_changes`] — `Q_strncpy(result)`, `result[255]=0`,
  `valid=false`, `callback(!file_name.is_empty())` по исходному (не обрезанному) имени.
- [`reject_changes`] = `apply_changes("")` + hide; [`save_and_pop_menu`] =
  `get_text(current_index)` → apply → hide; [`update_extra`] =
  при `global.preview` всегда `pic_load(current_name)`, включая пустое имя (квирк C).
- [`init`] (C++ `_Init`, порядок и значения дословно): `flags |= QMF_DROPSHADOW`,
  `set_model` (сразу `model.update`, как `CMenuTable::SetModel` в C),
  `onChanged=UpdateExtra`, `fileList.SetRect(360,230,-20,465)`, `update_extra()`,
  `preview.SetRect(72,380,196,196)`, элементы `Background, Done(PC_DONE,SaveAndPopMenu),
  Cancel(PC_CANCEL,RejectChanges), Preview, FileList` (баннер в C закомментирован — отсутствует).
- [`vid_init`] (`_VidInit`): `preview.visible = global.preview`.
- [`ui_file_dialog_menu`] + `ADD_MENU_NAME="menu_filedialog"`, `ADD_MENU_PARENT=None`.
- Константы `UI_MAXGAMES=1024`, `FILE_PATH_LEN=95`, `MAX_PATTERNS=32`, `PATTERN_LEN/RESULT_LEN=256`,
  `ART_BANNER`, `ART_GAMMA` (не используется, как в C).

## Stub / минимальное (dedup)

- Трейты [`FileListEngine`] (`get_files_list`) и [`GraphicsEngine`] (`fill_rect/pic_set/pic_draw_trans/pic_load`)
  вместо `EngFuncs::*`/`UI_FillRect` — реализация только у вызывающего движка.
- [`FileListTable`] — минимальный срез `CMenuTable`: flags/rect/current_index/top_item/num_rows,
  `set_current_index` с клампом `bound(0,idx,rows)` и правкой `iTopItem` как в C.
  Клавиатура (`KeyUp/KeyDown/MoveView`), `Draw`, сортировка, firing `onChanged` при навигации — нет
  (есть [`on_file_list_changed`]-эквивалент вызова `update_extra`).
- `Show/Hide` фреймворка — только флаг `visible`; скейлинг координат `m_scPos/m_scSize`
  (`CalcPosition/CalcSizes`), жизненный цикл `_Init/_VidInit`, регистрация `ADD_MENU` в реестре меню — нет.
- Локализация `L(...)`: хранятся сырые ключи `"Done"/"GameUI_Cancel"/...` как есть.

## Отклонения по безопасности (вместо UB/null-call из C)

- `get_text(line >= UI_MAXGAMES)` → `""` (в C при count=1024 — чтение за массивом).
- Паттерн `k >= 32` → `""` (в C — OOB чтение `patterns[k]` при `npatterns > 32`).
- `callback = None` → no-op (в C вызов NULL-указателя).
- Обрезка по байтам может разрезать UTF-8 → чтение через `String::from_utf8_lossy`.

## NEEDS (dedup при слиянии)

- Свести с общими типами: `UiFileDialogGlobal` (BaseMenu.h), `Himage` (menu_int.h),
  `Point/Size/Rect` (BaseItem.h), `QMF_DROPSHADOW` (Primitive.h), `PC_DONE=19/PC_CANCEL=14`
  (BtnsBMPTable.h), `UI_MAXGAMES` (BaseMenu.h), `q_strncpy`/`bound` (двигатель/Utils.h).
- `FileListModel` vs общий `CStringArrayModel`/`CMenuBaseArrayModel`: не портированы
  `GetCellText`, `GetColumns()=1`, `Sort` из `BaseModel`.
- `Preview` vs общий `CMenuAction`/`CMenuBaseItem` (флаги, видимость-скейлинг, `SetVisibility`).
- Реализации трейтов движком: `GetFilesList`, `PIC_Load/Set/DrawTrans`, `UI_FillRect`;
  синглтон `uiFileDialog` и его `Show/VidInit` жизненный цикл фреймворка.
- Вне этого файла: `CMenuTouchButtons::OpenFileDialog` выставляет `npatterns=7`,
  заполнив только `patterns[0..6)` — пустой 7-й паттерн честно уходит в движок (квирк сохранён,
  в C++ там же TODO «Remove uiFileDialogGlobal»).

## Проверка

- 21 юнит-тест в `src/lib.rs` (конкатенация паттернов, обрезка 94/255, кап 1024 с внешним
  перебором, off-by-one/stale в `get_text`, пустой паттерн, callback-семантика,
  reject/save-pop, preview on/off и пустое имя, layout `_Init`, `_VidInit`, `Draw`, клампы).
- PASS 1: cargo test не запускался — проверка центральным оркестратором.

## Счётчики

- C++ функций портировано реально: 10 (`Update`, `GetText`, `Draw`, `ApplyChanges`,
  `RejectChanges`, `SaveAndPopMenu`, `UpdateExtra`, `_Init`, `_VidInit`, `UI_FileDialog_Menu`) + 2 хелпера (`q_strncpy`, `bound`).
- Публичных типов: 9 (`UiFileDialogGlobal`, `FileListModel`, `FileListTable`, `Preview`,
  `CMenuFileDialog`, `DialogButton`, `ButtonAction`, `MenuItemKind`, `Rect`+`Point`/`Size`) + 2 трейта.
- Стабов движка/фреймворка: 2 трейта (6 методов), `Show/Hide` — флаг, `ADD_MENU` — константы.

## DEDUP wave2E

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`; `xtypes` не правился).

- **Заменено (3)**: `Point { x, y: i32 }`, `Size { w, h: i32 }` и плоский `Rect { x, y, w, h: i32 }` — локальные определения удалены, `pub use xtypes::{Point, Rect, Size};` (публичные имена сохранены). Канонический `Rect { pt, sz }` layout-идентичен (16 байт: x→`pt.x`, y→`pt.y`, w→`sz.w`, h→`sz.h`).
- **Flat Rect**: прямых доступов `rect.x/.y/.w/.h` в файле не было — только `Rect::new(x, y, w, h)` и `Rect::default()` (у канона та же сигнатура/значение, вызовы без изменений; литералы `Point { x, y }`/`Size { w, h }` валидны для канона). Локальный `impl Rect::set_rect` удалён как покрытый каноном: единственное место вызова `FileListTable::set_rect` смаплено на канонический `self.rect.set(x, y, w, h)`.
- **KEPT локально: ничего** (beyond-canon impls/полей у Point/Size/Rect нет; `set_rect` — имя-метод канона `set`, не отдельная семантика).
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup2e-W3-B185 cargo test`): `test result: ok. 21 passed; 0 failed; 0 ignored` (+ doctests `0 passed`). Baseline до миграции — тот же счётчик 21. (Warnings — только из самого `xtypes`, не из этого крейта.)
