# W3-B140 — порт `xash3d/mainui/Primitive.h` (242 строки)

Standalone-крейт `w3_b140`, edition 2021, ноль зависимостей. Файлы только в `batches/W3-B140/` (PASS 1: `cargo test` не запускался — центральный прогон у оркестратора).

## API

- Хелперы (макросы/шаблон C++ → функции): `BIT(n) -> u32` (const fn, `1u32 << n`); `isrange(min, value, max)`; `bound(min, num, max)` (логика макроса 1:1, включая `min > max`); `Q_min`/`Q_max`; `SetBits(&mut T, bits)` / `ClearBits(&mut T, bits)` / `FBitSet(v, bit) -> bool` (generic по `BitOrAssign`/`BitAndAssign+Not`/`BitAnd+PartialEq+Default`; в C++ `FBitSet` возвращал само `&` — здесь `bool`).
- Engine-константы (безымянные enum): `GAME_NORMAL=0`, `GAME_SINGLEPLAYER_ONLY=1`, `GAME_MULTIPLAYER_ONLY=2`; `KEY_CONSOLE=0`, `KEY_GAME=1`, `KEY_MENU=2` (`i32`).
- Флаги `QMF_*` (`u32` = `BIT(n)`): `GRAYED=1<<1`, `INACTIVE=1<<2`, `DROPSHADOW=1<<4`, `SILENT=1<<5`, `HASMOUSEFOCUS=1<<6`, `MOUSEONLY=1<<7`, `NOTIFY=1<<9`, `HASKEYBOARDFOCUS=1<<11`, `DIALOG=1<<12`, `DISABLESCAILING=1<<13` (орфография оригинала), `EVENTSIGNOREFOCUS=1<<14`, `CLOSING=1<<29`, `HIDDENBYPARENT=1<<30`, `HIDDEN=1<<31`. Закомментированный в оригинале `QMF_ACT_ONRELEASE=BIT(10)` не перенесён.
- Enum'ы (`#[repr(C)]`, вариант 0 — `Default`, `as_i32()`): `ETextAlignment` (`QM_CENTER=0`, `QM_TOP=1`, `QM_BOTTOM=2`, `QM_LEFT=4`, `QM_RIGHT=8`, комбинации `TOPLEFT=5/TOPRIGHT=9/BOTTOMLEFT=6/BOTTOMRIGHT=10`); `EFocusAnimation` (`QM_NOFOCUSANIMATION/HIGHLIGHTIFFOCUS/PULSEIFFOCUS` = 0/1/2); `ELetterCase` (`QM_NOLETTERCASE/LOWERCASE/UPPERCASE` = 0/1/2); `ERenderMode` (`QM_DRAWNORMAL/DRAWHOLES/DRAWTRANS/DRAWADDITIVE` = 0/1/2/3).
- `Point { x, y: i32 }`: `new`, `Default=(0,0)`; `Add/Sub<Point>`, `AddAssign/SubAssign<Point>`, `Add<Size>`, `SubAssign<Size>` (корректно), `AddAssign<Size>`; `Mul<f32>/Div<f32>` — `(x as f32 * scale) as i32`, усечение к нулю как `(int)(x * scale)`; `scale_with(sx, sy)` + алиас `Scale(sx, sy)`.
- `Size { w, h: i32 }`: `new`, `Default=(0,0)`; `Add/Sub<Size>`; `AddVertical/add_vertical(&Size)` → `Size(w, a.h+h)`; `AddHorizontal/add_horizontal(&Size)` → `Size(w+a.w, h)`; `Mul<f32>/Div<f32>`, `scale_with`/`Scale` — как у `Point`.
- `Rect { pt: Point, sz: Size }`: `new(x, y, w, h)`, `from_point_size(pt, sz)`, `From<(Point, Size)>`; `IsInside/is_inside(&Rect)` — по коду оригинала «`b` целиком внутри `self`, границы включительно» (`l2 >= l1 && r2 <= r1` по обеим осям, `r = pt + sz` покомпонентно).

## NEEDS

- **Dedup (локальные типы)**: `Point`/`Size`/`Rect` определены здесь — это каноничное определение для mainui; при слиянии батчей интегратор оставляет одно определение и переиспользует отсюда (в файле внешних `#include` нет, чужих типов не требуется).
- **`Scale()` требует глобалку**: в `Primitive.h` метод только объявлен; определение — `BaseMenu.cpp:134-142` через `uiStatic.scaleX/scaleY` (`float`, `BaseMenu.h:96-97`). В Rust нет глобалки: вызывающий передаёт факторы явно — интегратор берёт их из `uiStatic` своего батча и зовёт `scale_with(sx, sy)`. Математика та же: `int * float` → усечение к `int`.
- **Баги оригинала сохранены verbatim (не «чинить» при dedup без решения)**: (1) `Size::PartialEq` — `w == other.w && w == other.w`, `h` игнорируется (поэтому `Hash` у `Size` — только по `w`); (2) свободный `Point - Size` (`Sub<Size>`) прибавляет, как `+`. Корректный минус — только `Point -= Size`. `Rect: PartialEq` выведен и наследует баг (1) для `sz.h`.
- **Отличия Rust от макросов**: `bound`/`Q_min`/`Q_max`/`isrange` — функции, аргументы вычисляются один раз (макросы в C++ — до трёх); деление `Mul/Div<f32>` на `0.0` в C++ — UB, в Rust `as i32` насыщает (`i32::MAX/MIN`, NaN→0).
- Вершин/квадов (quad generation) в этом заголовке нет — только перечисленные примитивы и операторы; генерация вершин живёт в потребителях (`BaseMenu.cpp` и др.) и сюда не входит.

## DEDUP wave1

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`).

- **Заменено (0)**: дублей канонических типов (`byte`/`word`/`uint`/`ulong`/`vec_t`/`vec3_t`/`qboolean`/…) в файле нет — ни одного локального алиаса/определения из списка канона не найдено, код не менялся (зависимость добавлена по правилам волны, не используется).
- **Оставлено локально (0)**: нечего оставлять — `Point`/`Size`/`Rect`, enum'ы `ETextAlignment`/`EFocusAnimation`/`ELetterCase`/`ERenderMode`, хелперы `BIT`/`SetBits`/… в каноне `xtypes` отсутствуют и являются собственными типами этого заголовка.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W3-B140 cargo test`): `test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`).

## DEDUP wave2

Канон: `xash3d-rs/xtypes` (`Point{x:i32,y:i32}`, `Size{w,h}`, `Rect{pt,sz}`); зависимость `xtypes` уже была добавлена в wave1. `xtypes` и фасад не тронуты.

- **Заменено (0)**: нет.
- **Оставлено локально (3)**:
  - `Point` — kept-local: has inherent impls `scale_with`, `Scale` сверх канонического `new()` + trait-impls `Add/Sub<Point>`, `AddAssign/SubAssign<Point>`, `Mul<f32>/Div<f32>`. Отдельно: свободные операторы `Point ± Size` (`impl Add<Size>/Sub<Size>/AddAssign<Size>/SubAssign<Size> for Point`) сохранены локально verbatim, включая баг `Sub<Size>` (прибавляет, как `+`).
  - `Size` — kept-local: has inherent impls `add_vertical/AddVertical`, `add_horizontal/AddHorizontal`, `scale_with/Scale` + trait-impls `Add/Sub/Mul<f32>/Div<f32>` и ручные `PartialEq/Eq/Hash`. Про баг `Size::eq` (`self.w == other.w && self.w == other.w`, `h` игнорируется, `Primitive.h:171`): в этой волне он сохранён verbatim именно потому, что `Size` оставлен локальным; при будущей дедупликации переход на derived `Eq/Hash` канона осознанно отклоняется от C++ (исправляет баг) — как задокументировано в `DEDUP_SURVEY.md`.
  - `Rect { pt, sz }` — kept-local: has inherent impls `is_inside`/`IsInside` (канонические `new(x,y,w,h)`/`from_point_size` совпадают) + `impl From<(Point, Size)>`.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W3-B140 cargo test`): `test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`). Тест `size_eq_bug_verbatim` по-прежнему проходит (баг сохранён локально).

## MAINUI MENU (2026-12-19, аудит)

Аудит против `Primitive.h`: REAL — Point/Size/Rect, операторы, QMF/QM
флаги, bound/Q_min/Q_max. Заглушек нет; баги оригинала сохранены
(`Size PartialEq` игнорирует h; `Point-Size` прибавляет). `Scale()`
требует факторы параметрами (глобалка uiStatic — B127).
Интегратор: dedup Point/Size/Rect в один канон (xtypes).
Тесты: `9 passed; 0 failed; 0 ignored` (baseline).

