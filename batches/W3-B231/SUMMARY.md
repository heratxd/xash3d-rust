# W3-B231 — vgui_clip.cpp → Rust (crate `w3_b231`)

Порт `xash3d/vgui_support/vgui_clip.cpp` (124 строки): 2D scissor-клиппинг
для VGUI. Standalone-крейт: package `w3_b231`, edition 2021, **zero deps**,
`src/lib.rs` + этот файл.

## API done (3/3 функции файла + 1 inline-хелпер — все реальные)

Статики C (`g_ScissorRect`, `g_bScissor`) свёрнуты в [`Scissor`]
(дефолт: rect {0,0,0,0}, disabled — как нулевая инициализация в C).
Методы и free function-обёртки с сигнатурами C:

- `Scissor::enable_scissor(enable)` / free `enable_scissor(&mut Scissor, enable)`
  — `EnableScissor(qboolean)`.
- `Scissor::set_scissor_rect(left, top, right, bottom)` / free
  `set_scissor_rect(...)` — `SetScissorRect`; `Assert(left <= right)` и
  `Assert(top <= bottom)` до присваивания сохранены как `assert!`.
- `Scissor::clip_rect(in_ul, in_lr, out_ul, out_lr) -> bool` / free
  `clip_rect(&Scissor, ...)` и `clip_rect_host::<H: ScissorHost>(...)` —
  `ClipRect(vpoint_t*, vpoint_t*)`; false = полностью вне сциссора.
  Плюс owned-обёртка `clip_rect_owned -> Option<(Vpoint, Vpoint)>`.
- `interp_t_coord(val, mins, maxs, t_min, t_max)` (free fn) — inline
  `InterpTCoord` из C: при `mins == maxs` процент 0.5.

Дословные квирки оригинала сохранены:

1. Сравнения int-прямоугольника с float-точками — через `as f32`,
   как неявное приведение в C (`left > inUL.point[0]` и т.д.),
   включая асимметрию: слева/сверху строго `>`, справа/снизу `<=`.
2. При полном отсечении (UL > LR по любой оси) возвращается false,
   но `point` выходов уже записан, а `coord` не тронуты — как в C.
3. Выключенный сциссор: выходы = входы целиком (обе координаты), true.

## Трейты / dedup-типы

- [`ScissorHost`] (dedup: статики vgui_clip.cpp) — `scissor_enabled()`,
  `scissor_rect()` + дефолтный `clip_rect` поверх состояния хоста.
  [`Scissor`] реализует трейт; ядро логики — `clip_rect_impl(enabled, rect, ...)`.
- Минимальные типы помечены `// dedup`: `Wrect`/`WrectT` (wrect_t,
  common/wrect.h; поля в исходном порядке `left, right, top, bottom` —
  внимание: `Wrect::new` этот порядок, а `set_scissor_rect` — C-порядок
  аргументов `left, top, right, bottom`), `Vpoint`/`VpointT` (vpoint_t,
  engine/vgui_api.h), `Vec2=[f32;2]` (vec2_t), `Qboolean=bool` (qboolean).
  Макрос `Assert` движка заменён `assert!` (см. выше).

## Stub / todo!()

Нет. Все 3 функции файла и хелпер — реальные, без заглушек.
Вызывающие (`vgui_surf.cpp`: `DrawTexturedRect`/`DrawQuad` и т.д.) —
вне этого файла, здесь не портируются.

## NEEDS

- При интеграции свести dedup-типы с общими определениями главного
  крейта: `Wrect` (wrect.h), `Vpoint`/`Vec2` (vgui_api.h), `Qboolean`.
- Заменить глобальный синглтон [`Scissor`] на инстанс движка:
  `EnableScissor`/`SetScissorRect`/`ClipRect` вызываются из
  `CEngineSurface` (панельный paint-стек) — в главном крейте нужен
  один общий экземпляр (или проброс через surface-состояние),
  иначе scissor-стейт разойдётся между панелями.
- `assert!` в `set_scissor_rect` паникует всегда; если в движке
  `Assert` — только debug-abort, при интеграции смягчить до
  `debug_assert!` по политике главного крейта.
- Квирк «false, но point записан» (см. выше) — если вызывающий код
  читает выходы после false, поведение обязано совпасть с C 1-в-1.

## Проверка

PASS 1: только запись файлов; центральный `cargo test` — за оркестратором.
Локально сверх PASS 1 сверено прямым `rustc --test` в /tmp (без
артефактов в крейте): 11/11 тестов — interp (концы/середина/вырожденный
диапазон), дефолт-состояние, disabled-passthrough, enabled без клипа,
частичный клип с интерполяцией координат, односторонние клипы
(слева/снизу), полное отсечение (false + нетронутые coord),
нулевой размер входа, оба assert'а на невалидный rect, free-функции
и хост через трейт.
