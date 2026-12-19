# W3-B149 — BaseItem.cpp/.h → Rust (PASS 1)

Источник: `xash3d/mainui/controls/BaseItem.h` (209 стр.) + `BaseItem.cpp` (337 стр.).
Крейт: `batches/W3-B149/` (`w3_b149`, edition 2021, zero deps, только `src/lib.rs`).
Проверка: `rustc --test` локально — 22 теста, все ok, без ворнингов (central `cargo test` — за оркестратором).

## Что сделано (реальная логика, не стабы)

- `CMenuBaseItem` (структ): все поля C++ (публичные — pub, protected — pub(crate)),
  конструктор 1:1 (имя `""`, `SetCharSize(QM_DEFAULTFONT)` → font=1/charSize=26,
  `QM_TOPLEFT`, флаги 0 и т.д.). Деструкторное `delete[] szName` заменено владением `String`.
- Виртуальные методы → трейт `MenuItem` с default-делегированием в inherent-методы базы:
  `Init/VidInit/Reload/KeyUp/KeyDown/Draw/Think/Char/MouseMove/ToggleInactive/SetInactive/
  Show/Hide/IsVisible/ToggleVisibility/SetVisibility/KeyValueData/_Event/IsAbsolutePositioned/
  CalcPosition/CalcSizes`. `ToggleVisibility/SetVisibility` в трейте диспетчеризуют
  виртуальные `Show/Hide/IsVisible`; `Calc*` в трейте — виртуальный `IsAbsolutePositioned`
  производного (общая приватная реализация `calc_position_impl/calc_sizes_impl`).
- Флаги: `ToggleInactive/SetInactive/Show/Hide/IsVisible/SetGrayed/ToggleGrayed` — бит-в-бит.
- `SetCharSize` для всех `EFontSizes` (font = fs+1, высоты 26/20/40).
- `CalcPosition/CalcSizes` — полностью: скейлинг через `UiGlobals`, `QMF_DISABLESCAILING`,
  отрицательные pos/size от экрана или от рендер-размера родителя, offset родителя,
  `m_scChSize *= scaleY` с усечением.
- `VidInit` — CalcPosition+CalcSizes+`SetDefault` цветов (promptText/promptFocus/inputFg).
- `_Event` — все ветки: pressed ставится ДО callback, released снимается ДО callback;
  released → `onReleasedClActive` только если валиден И `CL_IsActive()` (short-circuit);
  callback забирается и кладётся обратно (аналог копирования в C++).
- `IsCurrentSelected` — сравнение с `ItemAtCursor()` родителя.
- `PlayLocalSound` — пропуск по `QMF_SILENT`.
- `KeyValueData` — полностью: `xpos/ypos` (центр `c..`, отрицательные +640/+480,
  ремап ×1.6), `wide/tall`, `visible`, `enabled` (inactive+grayed), `labelText`
  (`m_bAllocName=true`), `textAlignment` west/east + лог неизвестного; всегда `true`.
  C-семантика `atoi` (пробелы/знак/нет цифр → 0) реализована локально.
- `SetCoord/SetSize/SetRect/GetRenderPosition/GetRenderSize/SetNameAndStatus/
  IsPressed/LastFocusTime` + доп. геттер `GetScaledCharSize`.

## Локальные типы движка (все помечены DEDUP в коде)

- `UiGlobals` + `MenuGlobals` (uiStatic-подмножество: screen/scale/цвета), `EngineFuncs` +
  `RecordingEngine` (`PlayLocalSound/CL_IsActive/Con_DPrintf`), `ItemsHolderLike`
  (`ItemAtCursor/GetRenderSize/GetPositionOffset`).
- Константы/типы: `QMF_GRAYED/INACTIVE/SILENT/DISABLESCAILING/HIDDEN`, `QM_TOPLEFT` и др.,
  `EFocusAnimation`, `ELetterCase`, `ETextAlignment=u32`, коды событий `QM_*`,
  `HFont`, `EFontSizes`, высоты шрифтов 20/26/40, цвета `0xFFF0B418/0xFFFFFF00/0xFF555555`.
- Минимальные `Point/Size` (операции, `Scale(ctx)`, `AddVertical/Horizontal`) и `CColor`
  (`Set/SetDefault/IsOk`, байты r/g/b/a) — копии из Primitive.h/Color.h.
  Баги Primitive.h (`operator-(Point,Size)` складывает; `Size==` только по `w`) НЕ повторены.

## NEEDS (dedup при сборке вместе)

- `Parent`: сырой fat-pointer `*const dyn ItemsHolderLike` (lifetime стёрт transmute в
  `SetParent`, контракт как в C++ — холдер живёт дольше потомка). `ParentAs<T>` —
  непроверяемый каст как `(T*)m_pParent`; заменить реальным типом холдера.
- `EventCallback`: union C++ (func/void/IH-члены/команда, `pExtra`, имя) схлопнут в
  `Box<dyn FnMut(&mut CMenuBaseItem)>`; при dedup с EventSystem.h вернуть `pExtra` и
  IH-варианты (`SetCommand`, member-pointer — стабы отсутствуют).
- `QM_DEFAULTFONT` взят без `CLIENT_DLL` (=0); `QM_LIGHTBLUR/QM_HEAVYBLUR` включены всегда
  (в C++ только под `MAINUI_RENDER_PICBUTTON_TEXT`).
- `SetLastFocusTime` добавлен (в C++ protected-поле ставят производные).
- Комменты C++ (`command` в KeyValueData, локализация в labelText, TODO nomulti) сохранены как комментарии, не реализованы — как в оригинале.

## Файлы

- `Cargo.toml` — пакет `w3_b149`, edition 2021, без зависимостей.
- `src/lib.rs` — порт + 22 юнит-теста (все ветки выше + trait-диспетч производного типа).

## DEDUP wave2

- Итог: **kept-local: impls**.
- `Point`/`Size` оставлены локально: inherent impl за пределами канона (`Scale(ctx)`/`scale()`, `AddVertical`/`AddHorizontal` у `Size`) плюс трейт-операторы `Add/Sub/AddAssign/SubAssign/Mul/Div` — для чужого типа недоступны (orphan rule). В `lib.rs` у `Point` оставлена пометка `kept-local: impls`. `Rect` в батче нет.
- В `Cargo.toml` добавлена зависимость `xtypes = { path = "../../xash3d-rs/xtypes" }`.
- Проверка: `CARGO_TARGET_DIR=/tmp/opencode/dedup2b-W3-B149 cargo test` — `22 passed; 0 failed` (+ doc-tests 0).

## DEDUP wave2-retry

Канон: `xash3d-rs/xtypes` (`Point{x:i32,y:i32}`, `Size{w,h}` — `ZERO`/`new`/`scale`/`add`/`sub`/`AddAssign`/`SubAssign`/`add_vertical`/`add_horizontal` на каноническом типе).

- **Заменено (2)**: `Point`, `Size` — локальные определения и impl удалены, `pub use xtypes::{Point, Size};`.
- **Оставлено локально (0)**: нет.
- **Смаплено на канон (поведение сохранено)**: `Scale(&dyn UiGlobals)` -> `scale(ctx.scale_x(), ctx.scale_y())` (внутренние вызовы в `calc_position_impl`/`calc_sizes_impl` + 2 assert'а теста); `AddVertical(&Size)` -> `add_vertical(a.h)` и `AddHorizontal(&Size)` -> `add_horizontal(a.w)` (2 assert'а теста); `p += Size::new(10, 20)`/`p -= Size::new(4, 6)` -> `p += Point::new(10, 20)`/`p -= Point::new(4, 6)` (канонические `AddAssign<Point>`/`SubAssign<Point>`, тест); `p * 0.5` -> `p.scale(0.5, 0.5)`, `p / 2.0` -> явное `(coord as f32 / 2.0) as i32` (тест).
- **Удалено как impl сверх канона (orphan rule, внутренних вызовов не было)**: `impl Add<Size>/Sub<Size>`, `impl Mul<f32>/Div<f32> for Point/Size`.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W3-B149 cargo test`): `test result: ok. 22 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`).

## MAINUI MENU (2026-12-19, аудит)

Аудит против `controls/BaseItem.cpp/.h`: REAL `CMenuBaseItem` (ctor квирк
font=1/charSize=26, все виртуальные через трейт `MenuItem` с default-
делегированием). Заглушки: `EventCallback` схлопнут в
`Box<dyn FnMut(&mut CMenuBaseItem)>` (dedup с B136 при интеграции),
`Parent` fat-pointer transmute.
Интегратор: при dedup вернуть pExtra/IH-варианты EventSystem (B136);
CMenuPicButton (B158) наследует этот базовый API.
Тесты: `22 passed; 0 failed; 0 ignored` (baseline).

## FULL MENU (2026-12-19)

Аудит против `controls/BaseItem.cpp/.h`: REAL `CMenuBaseItem` (ctor font=1/charSize=26, CalcPosition/CalcSizes скейлинг, `_Event` pressed-до-callback, released cl-active short-circuit, KeyValueData). Стабы: `EventCallback` схлопнут в `Box<dyn FnMut(&mut CMenuBaseItem)>`, `Parent` transmute, локальные `UiGlobals/EngineFuncs`.

Изменений нет (аудит-only): FULL MENU draw в W3-B190 использует fallback `sc_pos/sc_size` (пустой -> pos/size) до подключения этого Calc*.

Тесты: `22 passed; 0 failed; 0 ignored` (baseline, `CARGO_TARGET_DIR=/tmp/opencode/rt-b149menu2 cargo test`).

Спека для W3-B127: при dedup вернуть pExtra/IH-варианты EventSystem (B136); `CalcPosition/CalcSizes` подставить в `sync_all_sc_pos_size` W3-B190 вместо stand-in `sc=logical`. Для W2-B019: напрямую не нужен.
