# W3-B133 — xash3d/mainui/Coord.h

Порт одного заголовка (62 строки) в Rust, без зависимостей: только
`Point`/`Size` — простые координаты и размер меню. Тела `Scale()` в
заголовке нет (только объявления, строки 31 и 59) — взяты из
`BaseMenu.cpp:134-142`, где они читают глобалку `uiStatic.scaleX/scaleY`.

## API

- `Point { x: i32, y: i32 }` — C++ `struct Point` (`Coord.h:25-51`).
  - `Point::new(x, y)` — конструктор `Point(int,int)` (строка 28);
    `Point::default()` = `(0,0)` — конструктор по умолчанию (строка 27).
  - `Add`/`Sub` — `operator+`/`operator-` (строки 32-33), по значению
    (`Copy`), в C++ параметры — `Point&`.
  - `AddAssign`/`SubAssign` — `operator+=`/`operator-=` (строки 35-47).
  - `Mul<f32>`/`Div<f32>` — `operator*(float)`/`operator/(float)`
    (строки 49-50): `(coord as f32 * scale) as i32`, усечение к нулю,
    как неявное float->int в C++.
  - `scale(scale_x: f32, scale_y: f32)` — `Point::Scale()` (строка 31,
    тело `BaseMenu.cpp:134-136`): `Point(x*scaleX, y*scaleY)`. Множители
    — явные параметры вместо глобалки `uiStatic` (см. NEEDS).
- `Size { w: i32, h: i32 }` — C++ `struct Size` (`Coord.h:53-60`).
  - `Size::new(w, h)` / `Size::default()` = `(0,0)` (строки 55-56).
  - `scale(scale_x, scale_y)` — `Size::Scale()` (строка 59, тело
    `BaseMenu.cpp:139-142`): `Size(w*scaleX, h*scaleY)`.
  - Операторов у `Size` в `Coord.h` нет — не добавлены.
- Выведены только стандартные трейты (`Copy/Clone/Debug/Default/
  PartialEq/Eq/Hash`); `operator==` в `Coord.h` нет, derive — удобство,
  не часть C++ API. `int`->`i32`, `float`->`f32`.

Тесты (6): default/new обоих типов; `+ - += -=` для `Point`;
`*`/`/` на `f32` с усечением к нулю (в т.ч. отрицательные: `-7*0.5 -> -3`);
`Point::scale`/`Size::scale` с разными scaleX/scaleY и с `1.0/1.0`.

## NEEDS

- `Point`/`Size` здесь — dedup-дубли: тот же `Point`/`Size` повторно
  определены (с Суперсетом: `Size + - * /`, `operator==`, `AddVertical`/
  `AddHorizontal`, `Point += Size` и т.д.) в `mainui/Primitive.h:111-189`,
  и именно они используются в дереве; `Coord.h` нигде не инклудится
  (grep по `xash3d/` — только сам файл). При интеграции оставить одно
  каноническое определение на пару типов и смержить операторы из
  `Primitive.h`; этот крейт держит ровно API `Coord.h` (integrator: dedup).
- `Scale()`: глобалка `uiStatic.scaleX/scaleY: float` (`BaseMenu.h:96-97`,
  заполняется в `BaseMenu.cpp:1084-1095`) в крейт не портирована —
  `scale()` принимает оба множителя параметрами; потребители обязаны
  передать `uiStatic.scaleX`/`scaleY` (или свои эквиваленты).
- Деление на `0.0f32` и переполнение `i32` при `+ - += -=`: в C++
  это UB/неопределённо; в Rust `as i32` насыщается, а arithmetic в
  debug-тестах паникует при overflow — поведения не выдумывались,
  тестов на эти случаи нет.
- Тесты (PASS 1): файлы только записаны, `cargo test` не запускался —
  проверка на стороне оркестратора.

## DEDUP wave2

Канон: `xash3d-rs/xtypes` (`Point{x:i32,y:i32}`, `Size{w,h}`); зависимость `xtypes = { path = "../../xash3d-rs/xtypes" }` добавлена в `Cargo.toml`. `xtypes` и фасад не тронуты.

- **Заменено (0)**: нет.
- **Оставлено локально (2)**:
  - `Point` — kept-local: has inherent impl `scale(&self, f32, f32)` сверх канонического `new()` + trait-impls `Add/Sub/AddAssign/SubAssign`, `Mul<f32>/Div<f32>`.
  - `Size` — kept-local: has inherent impl `scale(&self, f32, f32)` сверх канонического `new()`.
  - `Rect` в файле нет.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W3-B133 cargo test`): `test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`).

## DEDUP wave2-retry

Канон: `xash3d-rs/xtypes` (`Point{x:i32,y:i32}`, `Size{w,h}` — `ZERO`/`new`/`scale`/`add`/`sub`/`AddAssign`/`SubAssign` на каноническом типе).

- **Заменено (2)**: `Point`, `Size` — локальные определения и impl удалены, `pub use xtypes::{Point, Size};` (receiver `scale(&self,...)` -> канонический `scale(self,...)`, тип `Copy` — вызовы без изменений).
- **Оставлено локально (0)**: нет. `Rect` в файле нет.
- **Смаплено на канон**: тест `point_mul_div_float_truncates_toward_zero` переписан без операторов `Mul<f32>`/`Div<f32>` (канон их не покрывает, orphan rule): `* 0.5`/`* 2.0` -> `scale(s, s)`, `/ 3.0` -> явное `(coord as f32 / 3.0) as i32`; численные ожидания те же.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W3-B133 cargo test`): `test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`).

## MAINUI MENU (2026-12-19, аудит)

Аудит против `Coord.h`: REAL Point/Size + scale с явными факторами.
Заглушек нет; `Scale()` без глобалки (факторы параметрами). Dedup: канон
Primitive.h (B140/xash3d-rs xtypes) — здесь kept-local impls.
Тесты: `6 passed; 0 failed; 0 ignored` (baseline).

