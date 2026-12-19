# W3-B141 — Scissor.cpp (89) + Scissor.h (37)

Порт в standalone-крейт `w3_b141` (edition 2021, zero deps), `src/lib.rs`, inline-тесты.
PASS 1: только файлы, `cargo test` центрально оркестратором.

## API сделано (REAL)

- `MAX_SCISSORS = 16` — константа оригинала.
- `crop_by_previous_scissors(pt, sz, &mut x, &mut y, &mut w, &mut h)` — дословный
  `CropByPreviousScissors`: пересечение rect с окном `(pt, sz)`, wrapping `i32`.
  Quirk сохранён: disjoint-rect даёт отрицательные `w`/`h` (clamp к 0 в C нет).
- `ScissorState` (= C `CScissorState`: `iDepth` + `coordStack`/`sizeStack` `[16]`;
  в C — глобальный `static scissor`, здесь инстанс для инъекции backend):
  - `push_scissor(backend, x, y, w, h) -> bool` — при `depth > 0`: `disable` +
    кроп текущим верхом стека, запись в стек, `enable(cropped)`, `depth++`.
    При переполнении (`depth + 1 > 16`): только лог, `false`, стек/GL не тронуты.
  - `push_scissor_point(backend, pt, sz)` — inline-overload из Scissor.h.
  - `pop_scissor(backend) -> bool` — `disable`, `depth--`, при `depth > 0`
    `enable` сохранённого верха; на пустом стеке только лог, `false`.
  - `depth()` / `coord_stack()` / `size_stack()` / `top()`.
- Тексты логов byte-exact: `UI::PushScissor: Scissor stack limit exceeded`,
  `UI::PopScissor: no stack` (через `backend.log`).

## Stub / интеграция

- `trait ScissorBackend { enable_scissor / disable_scissor / log }` — локальная
  замена `EngFuncs::PIC_EnableScissor` / `PIC_DisableScissor` / `Con_DPrintf` (GL).
  Реализаций движка в крейт нет; `NoopScissorBackend` — только clip-математика.
- Возвраты `bool` у push/pop — добавка к C `void` (диагностика отказов);
  GL-последовательность вызовов при успехе/отказе та же, что в C.

## NEEDS

- **dedup**: `Point{x,y}` / `Size{w,h}` — минимальные копии из `Coord.h`/
  `Primitive.h`; при интеграции заменить общими типами крейта (поля `x/y/w/h: i32`
  совпадают, `new()`/const ZERO есть).
- Интегратору: один `ScissorState` на UI-поток (вместо C-глобали) +
  `ScissorBackend` поверх `PIC_*`; `log` по умолчанию no-op — подключить
  `Con_DPrintf`, если нужны сообщения переполнения.

## Тесты (9 inline) — FIX PASS: cargo test GREEN, 9 passed / 0 failed

Фикс только в тесте `crop_disjoint_negative_size_quirk`: ожидание было `-90`,
по C (`Scissor.cpp:30-39`) — `-50` (окно `0..50`, rect `x=100,w=40` → `right=50`,
`w=50-100=-50`). Реализация не менялась — сверена с C дословно.

кроп внутри/совпадение, клип с 4 сторон + шире окна, disjoint → отрицательный
размер, полная push/pop-последованость с записью GL-вызовов (3 уровня вложенности),
overload `Point/Size`, лимит 16 (17-й — только лог), pop на пустом, disjoint-push
пробрасывает отрицательный размер в `enable`, `NoopScissorBackend`.

## DEDUP wave2

Канон: `xash3d-rs/xtypes` (`Point{x:i32,y:i32}`, `Size{w,h}`); зависимость `xtypes = { path = "../../xash3d-rs/xtypes" }` добавлена в `Cargo.toml`. `xtypes` и фасад не тронуты.

- **Заменено (0)**: нет.
- **Оставлено локально (2)**:
  - `Point` — kept-local: has inherent impl `pub const ZERO` (помимо канонического `new()`; в каноне аналога нет, используется в инициализации `[Point::ZERO; MAX_SCISSORS]`).
  - `Size` — kept-local: has inherent impl `pub const ZERO` (аналогично, `[Size::ZERO; MAX_SCISSORS]`).
  - `Rect` в файле нет.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W3-B141 cargo test`): `test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`).

## DEDUP wave2-retry

Канон: `xash3d-rs/xtypes` (`Point{x:i32,y:i32}`, `Size{w,h}`).

- **Заменено (2)**: `Point`, `Size` — локальные определения удалены, `pub use xtypes::{Point, Size};`. Локальные impl содержали только `ZERO`/`new`, идентичные каноническим, — API вызовов не изменился.
- **Оставлено локально (0)**: нет.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W3-B141 cargo test`): `test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`).

## MAINUI MENU (2026-12-19, аудит)

Аудит против `Scissor.cpp/.h`: REAL clip-математика (MAX_SCISSORS=16,
crop с disjoint-quirk → отрицательный размер). Заглушка: `ScissorBackend`
no-op (`NoopScissorBackend`) — GL за трейтом.
Интегратор: один `ScissorState` на UI-поток + бекенд поверх
`EngFuncs::PIC_EnableScissor/PIC_DisableScissor` (W3-B135).
Тесты: `9 passed; 0 failed; 0 ignored` (baseline).

