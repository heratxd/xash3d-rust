# W3-B224 — StringArrayModel.h → Rust (PASS 1, файлы только)

Источник: `xash3d/mainui/model/StringArrayModel.h` (57 строк).
Крейт: `batches/W3-B224/`, package `w3_b224`, edition 2021, **zero deps**, `src/lib.rs`.

## API done — `CStringArrayModel`, все реальные методы (2 ctor + 3 метода)

- `CStringArrayModel::from_ptrs(ptr: &[&str], count: i32)` — ctor 1 (`const char **, int`): `ArrayOfPtrs`, `offset = 0`, `count` как передан (не обязан равняться длине среза — как `m_iCount` в C++).
- `CStringArrayModel::from_chars(bytes: &[u8], offset: i32, count: i32)` — ctor 2 (`const char *, int, int`): `ArrayOfChars`, stride = `offset`.
- `update()` — пустой, дословно `void Update() { }` («by default, there is no need to update»). Наследники в C++ (FileListModel, CModelListModel и др.) переопределяют для перезаполнения буфера — здесь переопределение даёт impl трейта.
- `get_rows() -> i32` — `m_iCount` дословно (может быть 0/отрицательным, как передали).
- `get_text(line, console: &mut dyn ConPrintf) -> &str` — условие `line < 0 || line > m_iCount` и формат `StringArrayModel: wrong index %d of %d\n` дословно; при срабатывании печатает через `ConPrintf` и возвращает `""`. Указательный режим: `ptrs[line]` через `.get()`; плоский: `bytes[offset*line ..]` до первого NUL (или конца буфера), UTF-8.
- `get_text_default(line)` — та же `get_text` с `StderrConsole` (аналог вызова без хоста; в C++ `Con_Printf` всегда был под рукой).
- Трейт `MenuBaseArrayModel` (`get_rows` обязателен, `update` пустой дефолт, `get_columns == 1` и `get_cell_text == get_text(line)` — дефолты, в C++ `final`) реализован для `CStringArrayModel`.
- 9 юнит-тестов в `lib.rs` (по заданию PASS 1 не гонялись — центральный cargo test оркестратора): оба режима, печать при `line<0`/`line>count`, граница `line==count`, строка без завершающего NUL, выход за буфер, отрицательный offset, контракт базы (1 колонка, делегирование ячейки), no-op `update`.

## Faithful-расхождения (только там, где в C++ UB)

- Баг оригинала **сохранён**: проверка `line > m_iCount`, а не `>=`, поэтому `line == count` печать не вызывает и читает дальше. В указательном режиме возвращается `ptrs[count]`, если срез его содержит (C++ прочитал бы память за объявленным количеством); в плоском — строку `count`, если байты буфера до неё дотягиваются. Если за границей — `""` без печати (в C++ — UB).
- Union `m_u` → enum `StringArrayStorage`: ветвление при чтении в C++ шло по `m_iOffset != 0`, здесь — по варианту. Разница только на вырожденном входе «плоский буфер с offset=0» (в C++ type-punning в массив указателей); реальные вызовы передают stride 95 / CS_SIZE / `sizeof(элемента)`.
- Вычисление `offset * line` — в i64 с проверкой границ вместо int-указательной арифметики; отрицательный offset/выход за буфер → `""`.
- Не-UTF8 байты плоского буфера → `""` (в C++ ушли бы потребителю как есть); указатели ctor 1 — сразу `&str`, т.е. UTF-8 проверяется при построении.
- Обёртка `CStringArrayModel<'a>` заимствует срезы вместо владения указателями — lifetime обеспечивает, что оригинал в C++ держал сырые указатели.

## Stub / dedup (зависимости локально, помечены `dedup` в коде)

- Трейт `ConPrintf { con_printf(&mut self, msg) }` + `StderrConsole` (eprint!) — `EngFuncs::Con_Printf` (extdll_menu.h). Запись идёт форматом C++ один в один (`%d` → `{}`), включая завершающий `\n`.
- Трейт `MenuBaseArrayModel` — `model/BaseArrayModel.h` поверх `model/BaseModel.h`: только методы, нужные этому файлу (`Update`/`GetText`/`GetRows` + финальные `GetColumns`/`GetCellText`). Чистая виртуалка `Update` базы в C++ здесь — пустой дефолт трейта (переопределение `CStringArrayModel` пустое, наследники переопределяют в своих impl).

## NEEDS (для сведения в общий крейт)

- Настоящая иерархия `CMenuBaseModel`/`CMenuBaseArrayModel` (BaseModel.h/BaseArrayModel.h): остальные виртуалки базы (OnDeleteEntry, OnActivateEntry, GetAlignmentForColumn→QM_LEFT, GetCellType→CELL_TEXT/ECellType, GetLineColor, GetCellColors, IsCellTextWrapped, Sort), выполненные дефолты `final` (GetColumns/GetCellText) — при дедупе сверить, что трейтовые дефолты не расходятся с общей реализацией.
- Реальный `EngFuncs::Con_Printf` вместо `ConPrintf`/`StderrConsole`; решить, нужен ли вообще хост-параметр в `get_text` после дедупа или достаточно stderr/логгера общего крета.
- Наследники из menus: `CFileListModel` (FileDialog.cpp), `CModelListModel`/`CLogosListModel` (PlayerSetup.cpp), `CButtonListModel` (TouchButtons.cpp), `CProfiliesListModel` (TouchOptions.cpp) — все с `count=0` и своим `Update()`/перегрузкой `GetRows`; этот порт их `GetRows` не подменяет (базовый возвращает 0, как в C++).
- Потребители ctor 1: CFGScript (`new CStringArrayModel(pArray, iCount)`), статичные модели Audio (`lerpingStr`), Gamepad (`axisNames`), PlayerSetup (`g_LogoColors`) — при дедупе проверить, что `count` == длине массива и баг `line==count` никем не эксплуатируется как фича.
- OOB-проверку при дедупе не «чинить» молча на `>=`: в W3-B177 dedup-версия уже сделала `line >= count → ""` — при слиянии выбрать одно поведение и зафиксировать тестом.
