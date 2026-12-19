# W3-B234 — vgui_support/vgui_int.cpp (132 строки) → Rust

Пакет `w3_b234`, edition 2021, ZERO deps. Логика портирована по-настоящему:
все переходы состояния и порядок вызовов — из оригинала.

## Done (реальная логика)

- `VGuiInt` — поля-глобалы C (`g_api`, `g_FontCache`, `rootpanel`, `surface`, `staticApp`).
- `startup(width,height)`: ленивый `FontCache`; если панель есть — только
  `setSize` + return (без `DrawInit`/рестарта app); иначе создание панели
  (`setSize`, paint border/background=false, visible=true, курсор `dc_none`),
  `app.start()` + `setMinimumTickMillisInterval(0)`, `EngineSurface(rootpanel)`,
  `setSurfaceBaseTraverse`, `g_api->DrawInit()`.
- `shutdown()`: `app.stop()` → drop панели → drop surface → null.
  `FontCache` не освобождается (как в C).
- `paint()`: guards `!IsInGame() || !rootpanel`, `getEmbeddedPanel()==NULL`;
  `EnableScissor(true)` → `externalTick()` → `setBounds(0,0,w,h)` →
  `repaint()` → `paintTraverse()` → `EnableScissor(false)`.
- `get_panel()`: `*mut c_void` на корневой Panel или null.
- `init_api(api, input)`: заполняет слоты `Startup/Shutdown/GetPanel/Paint/
  Mouse/MouseMove/Key` и сохраняет копию таблицы как `g_api`.
- Free-обёртки на глобальном экземпляре (`thread_local! VGuiInt`) для plain
  fn-указателей: `v_gui_startup/shutdown/paint/get_panel`, `init_api`.
- Dedup-типы помечены в коде: `VguiApi` (vgui_api.h), `VGuiMouseAction/
  VGuiKeyAction/VGuiDefaultCursor`, `InputHandlers` (vgui_input.cpp),
  `Panel`/`Cursor`/`EngineSurface`/`EngineApp`/`FontCache`,
  трейт `ScissorHost` (vgui_clip.cpp). Конструктор `EngineSurface`
  повторяет extents из vgui_surf.cpp.
- Безопасные отклонения: null `g_api`/`draw_init`/`is_in_game` не крашат
  (в C — UB); владение — `Rc<RefCell<Panel>>` вместо `new/delete`.
- Тесты: 8 шт. (startup/shutdown/paint-guards/no-embedded/init_api/
  полный цикл paint+draw_init через глобал/cursor-дискриминанты).

## Stub

- `FontCache` — пустой тип (файл только создаёт его; логика — vgui_font.cpp).
- `Panel`/`EngineSurface`/`EngineApp`/`Cursor` — минимальные записи
  состояния под вызовы этого файла, не полная VGUI-реализация.
- `Panel::set_surface_base_traverse` — флаг вместо указателя на SurfaceBase
  (иначе цикл Rc: surface уже держит панель).

## NEEDS (интеграция при dedup)

- C-экспорт `InitAPI`/`InitVGUISupportAPI` (`#[no_mangle] extern "C"` с
  `*mut VguiApi`): сейчас `init_api(api, InputHandlers)` — Rust-сигнатура;
  при слиянии с батчем vgui_input.cpp обвязать `VGUI_Mouse/MouseMove/Key`
  напрямую и экспортировать.
- Деструктор `CEngineSurface` (`g_api->DrawShutdown()`, vgui_surf.cpp:47-49) —
  в C `delete surface` в `VGui_Shutdown` его дёргает, т.е. `DrawShutdown`
  вызывается после `stop()`/удаления панели; в Rust дроп `EngineSurface`
  `DrawShutdown` не вызывает (поля в локальной таблице нет, деструктор —
  батч vgui_surf). При wire-up звать при дропе surface в `shutdown()`.
- Алиасинг `g_api`: в C `g_api` указывает на таблицу движка, и поздние
  правки таблицы видны коду; здесь `init_api` сохраняет snapshot-копию.
  При интеграции хранить ссылку/указатель на живую таблицу.
- `EngineApp::main` (пустой стаб в vgui_main.h) не портирован — не нужен.
- Полный `VGuiKeyCode` (104 значения, `KEY_0=0..KEY_LAST=103`) и остальные
  поля `vguiapi_t` — dedup в `engine/vgui_api.h`.

## Проверка при верификации (PASS 1, lib уже был на диске)

- `cargo test --offline`: **8 passed, 0 failed** (повторно прогнан после
  правки ниже — стабильно зелёный). Остаются только warnings на
  сравнения fn-указателей в тестах/derive — не блокируют.
- Построчная сверка с `vgui_int.cpp`: порядок в `startup` (FontCache →
  resize-early-return → Panel флаги/курсор `dc_none` → `app.start` +
  minTick 0 → surface + traverse → `DrawInit`), в `shutdown`
  (stop → drop panel/surface, FontCache остаётся), в `paint`
  (guards `IsInGame`/embedded → scissor on → externalTick →
  setBounds/repaint/paintTraverse → scissor off) и в `init_api`
  (7 слотов) совпадают с оригиналом.
- Дискриминанты `VGuiKeyAction`/`VGuiMouseAction`/`VGuiDefaultCursor`
  и сигнатуры слотов `Startup/Shutdown/GetPanel/Paint/Mouse/Key/
  MouseMove` сверены с `engine/vgui_api.h:146-214` — совпадают.
- Исправлено при верификации: `get_panel()` возвращал `Rc::as_ptr`
  (адрес `RefCell<Panel>`); теперь `RefCell::as_ptr` — адрес самого
  `Panel`, как `(void*)rootpanel` в C. Тест обновлён соответственно.
- `Cargo.toml`: пакет `w3_b234`, edition 2021, ZERO deps — без изменений.
