# W3-B019 — gl_rstrobe.c → Rust (CONFIRM PASS)

Источник: `xash3d/engine/client/gl_rstrobe.c` (855 строк) → крейт
`batches/W3-B019/` (`w3_b019`, edition 2021, 0 зависимостей, единственный
файл `src/lib.rs`, 1313 строк).

Центральный отчёт `BATCH_TEST_REPORT4.md:173` (verbatim):

```
| W3-B019 | PASS | 0 | 0 |
```

Локальная перепроверка `cargo test` в `batches/W3-B019/` — GREEN, verbatim:

```
running 0 tests
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
   Doc-tests w3_b019
running 0 tests
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

Тестов в коде нет: `#[test]` — 0 (совпадает с `0` в report4). Компиляция
проходит с 25 warnings (в основном unused-параметры дефолтных `todo!()`-методов
трейта). Логика чистая/платформенная тестами не покрыта — PASS означает только
«компилируется», не «поведение верно».

## Реализовано (чистая логика, не заглушки)

Strobe/BFI: чередование нормальных и чёрных кадров по `gl_swapInterval`,
фазы (+) / (-) и периодическая смена фаз (swap), cooldown при нестабильном
FPS (standard deviation кольца `deltaArray[120]`, лимит `1.25`), рекурсия
`R_Strobe_Tick` при смене интервала (outer продолжает кадр после inner — как
в C), `_reset` трогает только core-поля, function-local `static` оригинала
живут полями `Strobe` с префиксами `fps_*` / `tick_*` / `draw_*` /
`debug_prev_*` и `_reset` их не трогает. Сохранены C-особенности из шапки
`lib.rs`: множитель `_dutyCycle`, `_badness_reduced` → `-inf` при `Diff==0` /
`+inf` при `200`, первый тик `cdTimer += currentTime - 0`.

Debug-анализ: diff-бары, PWM frequency/duty/period/phase-shift, brightness
reduction (actual/log/square/cube/other), `badness` / `badness_reduced`,
debug-строка `generate_debug_info` — настоящая математика, без GL.

## API (pub-items в `src/lib.rs`)

Top-level `pub` — 25: 9 констант, 9 типов, 7 функций.

| Группа | Имена |
|---|---|
| Константы (9) | `DEVIATION_LIMIT` (1.25), `DEVIATION_SIZE` (120), `GL_SCISSOR_TEST`, `GL_COLOR_BUFFER_BIT`, `CVAR_ARCHIVE`, `STROBE_CVAR_SPECS` (`[CvarSpec; 4]`: `r_strobe=0`, `r_strobe_swapinterval=0`, `r_strobe_debug=0`, `r_strobe_cooldown=3`), `PHASE_POSITIVE`, `PHASE_INVERTED`, `FRAME_RENDER` |
| Типы (9) | `ConRect`, `Rgba`, `GlEnum` (= `u32`), `CvarSpec`, `CountType` (7 вариантов), `FrameState(pub u32)` + `BitOr/BitAnd/BitOrAssign/BitAndAssign/BitXorAssign/Not`, `StrobePlatform` (трейт), `TodoStrobePlatform`, `Strobe` (31 pub-поле: 15 core C-`struct Strobe` + 16 полей бывших function-local `static`) |
| Свободные функции (7) | `loss_calculator`, `r_strobe_init` / `r_strobe_tick` / `r_strobe_draw_debug_info` (+ C-обёртки `R_Strobe_Init` / `R_Strobe_Tick` / `R_Strobe_DrawDebugInfo`) |

Методы (`pub fn` в impl, 35): `Rgba::new`; `FrameState::{contains, bits}`;
`Strobe::{new, reset_core, check_state, is_phase_inverted, is_normal,
is_positive, cooldown, standard_deviation, geometric_mean, arithmetic_mean,
current_fps, effective_fps, frequency, duty_cycle, positive_phase_shift,
negative_phase_shift, period, actual_brightness_reduction,
logarithmic_brightness_reduction, square_brightness_reduction,
cube_brightness_reduction, other_brightness_reduction, badness_reduced,
badness, frame_count, generate_diff_bar, generate_debug_info,
make_frame_black, process_frame, tick, draw_debug_info, init}`.

## Стабы / todo (счёт по коду)

- `todo!()` в коде: **25** — все дефолтные тела методов трейта
  `StrobePlatform` (25 методов: `double_time`, `is_in_console`,
  `is_in_menu`, `vid_fullscreen`, `gl_swap_interval`, `r_strobe`,
  `r_strobe_swapinterval`, `r_strobe_debug`, `r_strobe_cooldown`,
  `cl_showfps`, `scr_width`, `cls_active`, `cl_background`, `con_rect`,
  `enable`, `disable`, `scissor`, `clear_color`, `clear`, `set_2d_mode`,
  `cvar_get`, `cvar_set`, `msg_dev_warn`, `con_draw_string_len`,
  `con_draw_string`); плюс 3 упоминания в doc-комментариях (итого
  `grep -c 'todo!'` = 28). `unimplemented!` — 0, `TODO`/`FIXME` — 0,
  других `todo!()` вне трейта нет.
- `TodoStrobePlatform` — пустой стаб: любых вызовов трейта = panic через
  дефолты. Реальных реализаций платформы в крейту нет.
- За пределами трейта заглушек нет: вся математика, счётчики, `tick`,
  `process_frame`, `make_frame_black`, debug-вывод реализованы (вызовы
  наружу — только через `StrobePlatform`).

## NEEDS

1. **Интегратор**: реализовать `StrobePlatform` на реальном движке —
   `Sys_DoubleTime`, `CL_IsInConsole/Menu`, cvar'ы
   (`vid_fullscreen`, `gl_swapInterval`, `r_strobe*`, `cl_showfps`,
   `scr_width`), `cls.state`/`cl.background`, `con_rect`, `pglEnable/
   Disable/Scissor/ClearColor/Clear`, `R_Set2DMode`, `Cvar_Get/Set`,
   `MsgDev(D_WARN)`, `Con_DrawStringLen`/`Con_DrawString`.
2. **Тесты**: отсутствуют полностью (0). Чистую математику и `tick`-switch
   желательно покрыть при интеграции — сейчас верифицирована только
   компиляция.
3. **DEDUP** (4 локальных типа/константы, помечены `DEDUP` в коде; 5-е
   вхождение — заголовок секции): заменить каноном движка при интеграции —
   `ConRect` ← `rectf_t` (`common/wrect.h`), `Rgba` ← `rgba_t`,
   `GlEnum`/`GL_SCISSOR_TEST`/`GL_COLOR_BUFFER_BIT` ← `GLenum` (gl.h),
   `CVAR_ARCHIVE` ← `engine/common/crtlib.h:74` (`BIT(0)`).

Итог: `cargo test` в `batches/W3-B019` — 0 passed, 0 failed (GREEN,
подтверждает report4 PASS). `target/` и `Cargo.lock` после проверки
удалены.

## REALIZATION PASS (W3-B019)

Заменены стабы платформы на реальную реализацию. Счёт до/после:

| | до | после |
|---|---|---|
| `todo!()` в trait-дефолтах `StrobePlatform` | 25 (grep с докстроками — 28) | **0** |
| `TodoStrobePlatform` (пустой стаб) | был | **удалён** |
| trait-методы без дефолтов (required) | 0 | 25 |
| реализация платформы | нет | `RealStrobePlatform` — все 25 методов реальны |
| тестов | 0 | 16 |

Решение по FFI: самодостаточное подмножество в этом файле (стиль
W3-B003 `RealGl`: ручной `extern "C"`, `#[link(name = "GL")]`, без
внешних крейтов, `Cargo.toml` не тронут), а НЕ вызовы в
`w3_b003::RealGl` — его trait шире и кросс-батч линковка не нужна:
strobe использует только 5 GL-вызовов + GL-последовательность
`R_Set2DMode` из `gl_draw.c:244`. Контекст крейт не создаёт — вызовы
идут в текущий контекст интегратора. Режимы: `StrobeGlMode::Real`
(вызовы в libGL) / `Recording` (только запись в `gl_commands`, для
тестов без контекста) — один и тот же тип `RealStrobePlatform`,
конструкторы `new()` / `recording()`.

Per-method (25 методов trait'а):

| Метод | Реализация | Статус |
|---|---|---|
| `enable`/`disable`/`scissor`/`clear_color`/`clear` | `glEnable`/`glDisable`/`glScissor`/`glClearColor`/`glClear` (все `T` в `nm -D libGL.so.1`) + зеркальные поля | real |
| `set_2d_mode` | последовательность `gl_draw.c`: viewport→proj→identity→ortho→modelview→identity→disable(GL_CULL_FACE)→depthMask(false)→disable(GL_DEPTH_TEST)→color4f(1,1,1,1); false: depthMask(true), enable depth, loadMatrix проекции/мира из полей `projection_matrix`/`worldview_matrix`; кэш повторного `true` | real |
| `double_time` | монотонный `Instant` с создания (или `now_override`) | real |
| `cvar_get`/`cvar_set` + геттеры `r_strobe*`/`gl_swap_interval`/`vid_fullscreen`/`cl_showfps`/`scr_width` | HashMap-store: get создаёт с дефолтом и не трогает существующее (+ descriptions/flags), set перезаписывает, геттеры парсят store с C-фолбэками движка (`gl_swapInterval=0`, `cl_showfps=1`, `width=640`, `r_strobe_cooldown=3`) | real |
| `is_in_console`/`is_in_menu`/`cls_active`/`cl_background`/`con_rect` | поля состояния (интегратор синкает с глобалками движка) | real |
| `msg_dev_warn` | `eprintln!` + лог `warnings` | real |
| `con_draw_string_len` | портированный алгоритм `console.c:710` (цвет `^<digit>` пропуск, `\n` сброс, max по строкам), моноширинная метрика `char_width`/`char_height` | real |
| `con_draw_string` | запись `(x, y, text, color)` в `drawn_strings` | real-запись, NEEDS(font) на глиф-рендер |
| `get_error()` (новый хелпер) | `glGetError()` | real |

GL-символы сверх trait'а для `set_2d_mode` — тоже все в libGL
(`nm -D`: glViewport/glMatrixMode/glLoadIdentity/glOrtho/glDepthMask/
glColor4f/glLoadMatrixf/glGetError — `T`). NEEDS по отсутствующим
GL-входам нет: 0 методов требуют load_proc/dlsym.

Остающиеся NEEDS (не `todo!()`):
1. **GL-контекст** создаёт интегратор (как W3-B003); без него Real-режим
   вызывать нельзя — для безконтекстных тестов Recording-режим.
2. **Шрифт**: настоящая отрисовка глифов `Con_DrawCharacter` живёт в
   `console.c`/`gl_draw.c` (атлас шрифта) — вне этого файла;
   `con_draw_string` записывает вызовы, метрика длины реальна.
3. **Синхронизация состояния**: интегратор заполняет поля платформы
   (`in_console`, матрицы RI, размер вьюпорта, `con_rect`) из глобалок
   движка — аналог чтения глобалок в C.
4. DEDUP-типы (п.3 исходного NEEDS) без изменений.

Тесты (16, впервые в этом батче): чистая математика (loss/means/
stddev, duty_cycle/cooldown, FPS-семейство/frequency/period,
badness -inf-фичи при diff==0, reset_core не трогает function-local
static'и, frame_count mapping, diff-bar/debug-info), платформа
(cvar-store+фолбэки, метрика Con_DrawStringLen, последовательность и
кэш set_2d_mode, scissor-ветка make_frame_black при консоли),
интеграция tick (normal→black чередование на interval=1, автосброс
r_strobe при gl_swapInterval=0 + V-SYNC warning), draw_debug_info
позиция top-right, double_time (override + монотонность Real),
наличие всех 13 GL-символов без контекста (вызовов без контекста
нет).

Проверка: `cargo test` с `CARGO_TARGET_DIR=/tmp/opencode/real-w3b019` —
**16 passed; 0 failed** (+ doc-tests 0). Тестовый бинарь линкуется с
`libGL.so.1` (проверено `ldd`). 1 предсуществующий warning
(unused_parens в tick) не тронут. Артефакты (`Cargo.lock`, target)
после проверки удалены; `src/lib.rs` — 1973 строки.
