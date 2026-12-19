# W3-B150 — порт `xash3d/mainui/controls/BaseWindow.cpp` (186) + `BaseWindow.h` (109)

Standalone-крейт `w3_b150`, edition 2021, ноль зависимостей. Файлы только в `batches/W3-B150/` (PASS 1; локально `cargo test` с внешним target — 22/22 ok, центральный прогон у оркестратора).

## API сделано (REAL)

- `MenuBaseWindow` (= `CMenuBaseWindow`, алиас сохранён): поля публичного
  `CMenuBaseItem` (`i_flags`, логические `pos`/`size`, `name`/`szName`),
  `background: BackgroundBitmap`, `allow_drag` (`bAllowDrag`), `transition_type`
  (`eTransitionType`), рендер `sc_pos`/`sc_size` (геттеры/сеттеры),
  курсоры `cursor`/`cursor_prev`, `parent` (`m_pParent`), `stack_id`
  (`m_pStack`), `transition_start_time`, drag-состояние (`holding`,
  `hold_offset`). Конструкторы: `new()` (`"Unnamed Window"`), `with_name`,
  `with_id` (id окна в стеке: в C — адрес `this`; здесь счётчик/`WindowId`).
- `EAnimation` (`#[repr(C)]`, `AnimNo=0/AnimOut=1/AnimIn=2`, `Default=AnimNo`,
  константы-алиасы `ANIM_NO/ANIM_OUT/ANIM_IN`, `as_i32()`).
- `show(env)`: порядок C 1:1 — `init`/`vid_init`/`reload`, `stack_add`,
  `cursor=0`, `cursor_prev=-1`, `mouse_move(cursor)`, `EnableTransition(ANIM_IN)`.
  Мёртвая ветка `#else` при `#if 1` не перенесена.
- `hide(env)`: на главном стеке прямой `play_local_sound_direct(UI_SOUND_OUT)`
  (мимо `QMF_SILENT`, как `EngFuncs::PlayLocalSound`), `stack_remove`,
  `ANIM_OUT`. `save_and_pop_menu(env)`: `client_cmd(false, "trysaveconfig\n")` + `hide`.
- `key_down`/`key_up`: `K_MOUSE1`+`allow_drag` → `drag_drop(bool)` (offset = курсор);
  Escape (`K_ESCAPE`|`K_B_BUTTON`) → `hide` + элементный звук с проверкой
  `QMF_SILENT`, `true`; иначе делегирование базе (возвраты базы пробрасываются).
- `draw(env)`: drag-сдвиг `sc_pos` на дельту курсора → `calc_items_positions` →
  `base draw`; условия `!is_root && holding && allow_drag` как в C.
- `draw_animation(env)`: alpha = elapsed/`TTT_PERIOD` (IN) или `1-…` (OUT),
  enable/draw/disable, `false` пока идёт; без клампа. `ANIM_NO` — сразу `true`
  (в C там неинициализированная `alpha` — UB, см. NEEDS).
- `enable_transition` (тип + старт из `real_time_ms`), `disable_transition`
  (только тип, старт не тронут — как inline в хедере).
- `is_maximized(env)`: `!QMF_HIDDEN && sc_pos==(0,0) && isrange(±1 по ширине/высоте)`.
- `is_visible(env)` — проброс в стек; `is_window()`/`is_absolute_positioned()` = `true`;
  `link(Option<ItemsHolderId>)`, `parent_id()`, `window_stack()`/`set_window_stack()`.
- `key_value_data(env, key, data)`: quirk сохранён — `enabled`/`visible` глотаются
  (`true`, без применения); геометрия (`xpos/ypos/wide/tall`) применяется и в
  `background`, и в само окно; далее база: геометрия, `labelText` → `name`,
  `textAlignment` west/east (неизвестное — `log` byte-exact
  `KeyValueData: unknown textAlignment %s\n`). Геометрия — дословный
  `CMenuBaseItem::KeyValueData`: центр `c` → 320/240, отрицательные → +640/+480,
  умножение на `REMAP_RATIO=1.6` с усечением.
- Хелперы/константы: `isrange`, `is_escape`, `c_atoi`, `QMF_HIDDEN/QMF_SILENT`,
  `K_MOUSE1=241`, `K_ESCAPE=27`, `K_B_BUTTON=208`, `TTT_PERIOD=200.0`,
  `UI_SOUND_OUT="media/launch_dnmenu1.wav"`, `QM_CENTER/LEFT/RIGHT`,
  `MAIN_MENU_STACK_ID=0`.

## Stub / интеграция

- Трейты окружения: `WindowEngine` (курсор/`realTime`/экран из `uiStatic`+`gpGlobals`,
  `play_local_sound_direct`, `client_cmd`, alpha-фактор, `log`,
  `is_main_menu_stack`, `stack_add/remove/is_visible`) — движок не реализован,
  только `NoopBaseWindowEnv` (пустой стек, 800x600).
- `ItemsHolderBehavior` — делегирование базовому классу (`Init/VidInit/Reload/
  MouseMove/KeyDown/KeyUp/Draw/CalcItemsPositions`) с нейтральными дефолтами;
  реальный `ItemsHolder` — отдельный батч. Объединение — `BaseWindowEnv`
  (супертрейт+blanket impl). Все методы окна принимают `&mut E: BaseWindowEnv`.
- `BackgroundBitmap` (`CMenuBackgroundBitmap`) — минимальная dedup-копия:
  только `pos`/`size` + геометрия `KeyValueData`; отрисовка фона — отдельный батч.

## NEEDS

- **dedup**: `Point`/`Size` — минимальные копии из `Coord.h`/`Primitive.h`
  (канон — W3-B140); `QMF_*`, `K_*`, `isrange`, `is_escape`, `c_atoi`,
  `TTT_PERIOD`, `UI_SOUND_OUT`, `QM_*` — локальные копии констант/хелперов
  `Primitive.h`/`keydefs.h`/`Utils.h`/`PicButton.h`/`BaseMenu.cpp`; при
  слиянии оставить по одному определению.
- **Стек окон**: `stack_add/remove/is_visible` и `is_main_menu_stack` —
  интегратор вешает на порт `WindowSystem` (`CWindowStack` + `uiStatic.menu/
  client`); логика `Add`/`Remove`/`IsVisible` сюда не перенесена (чужой батч).
  `set_window_stack` нужен подклассам типа client-окон (`&uiStatic.client`).
- **Виртуалы C++ → флаги/обёртки**: `IsRoot()` (виртуальный `false`) —
  поле `is_root` + `set_root(bool)`; `DrawAnimation()`/`SaveAndPopMenu`
  переопределения подклассов интегратор делает обёрткой вокруг дефолта.
- **Alpha-звук/время**: `enable_alpha_factor`/`disable_alpha_factor`,
  `play_local_sound_direct`, `client_cmd`, `log` — на живые
  `UI_EnableAlphaFactor/UI_DisableAlphaFactor`, `EngFuncs::*`, `Con_DPrintf`;
  `UI_SOUND_OUT` для CS16CLIENT-сборки — `""` (здесь не-CS16CLIENT значение).
- **Отклонения**: `ANIM_NO` в `DrawAnimation` — в C неинициализированный
  `alpha` (UB) заменён мгновенным `true`; `m_iTransitionStartTime` до первого
  `EnableTransition` в C не инициализирован — здесь 0; id окна вместо адреса
  объекта — интегратор держит `WindowId` уникальным (или использует счётчик).

## Тесты (inline; локально 22/22 ok, центральный прогон — у оркестратора)

22 теста: конструктор/дефолты, порядок `Show`, звук `Hide` на главном/чужом
стеке, Escape (двойной звук / подавление `QMF_SILENT`), делегирование базе,
drag down/up + сдвиг в `Draw` (root-окно без drag), анимации IN/OUT/NO/концы,
`disable_transition`, `IsMaximized` (границы ±1, позиция, hidden),
`SaveAndPopMenu`, проброс `IsVisible`, `Link`, `KeyValueData`
(enabled/visible-swallow, геометрия в окно+фон, label/alignment/лог),
`c_atoi`, `NoopBaseWindowEnv`.

## DEDUP wave2

- Итог: **kept-local: impls**.
- `Point`/`Size` оставлены локально: inherent impl содержат `ZERO` сверх канонического `new` (канон `ZERO` не предоставляет, а константа используется по всему крейту) — orphan rule. В `lib.rs` у `Point` оставлена пометка `kept-local: impls`. `Rect` в батче нет.
- В `Cargo.toml` добавлена зависимость `xtypes = { path = "../../xash3d-rs/xtypes" }`.
- Проверка: `CARGO_TARGET_DIR=/tmp/opencode/dedup2b-W3-B150 cargo test` — `22 passed; 0 failed` (+ doc-tests 0).

## DEDUP wave2-retry

Канон: `xash3d-rs/xtypes` (`Point{x:i32,y:i32}`, `Size{w,h}`).

- **Заменено (2)**: `Point`, `Size` — локальные определения удалены, `pub use xtypes::{Point, Size};`. Локальные impl содержали только `ZERO`/`new`, идентичные каноническим, — API вызовов не изменился.
- **Оставлено локально (0)**: нет.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W3-B150 cargo test`): `test result: ok. 22 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`).

## FULL MENU (2026-12-19)

Аудит против `controls/BaseWindow.cpp/.h`: REAL Show (Init/VidInit/Reload/stack_add/cursor=0/MouseMove/ANIM_IN), Hide (звук мимо SILENT на menu-стеке), KeyDown (drag/ESC Hide+звук/база), Draw (drag-сдвиг + ItemsHolder), DrawAnimation alpha, KeyValueData quirk. Стаб: `NoopBaseWindowEnv` (движок no-op дефолтами трейтов).

Изменений нет (аудит-only). Главное меню наследует эту цепочку через W3-B155 Framework; W3-B190 `draw` повторяет ItemsHolder/Framework порядок без стека окон (dedup).

Тесты: `22 passed; 0 failed; 0 ignored` (baseline, `CARGO_TARGET_DIR=/tmp/opencode/rt-b150menu2 cargo test`).

Спека для W3-B127: `WindowStack` (уже есть `SimpleWindowStack`) подключить к Show/Hide CMenuMain; `mouse_move` при Show выставить курсор (W3-B190 делает первый-видимый в vid_init). Для W2-B019: напрямую не нужен.
