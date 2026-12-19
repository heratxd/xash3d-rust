# W3-B136 — порт `xash3d/mainui/EventSystem.{h,cpp}` (164 + 115 строк)

Standalone-крейт `w3_b136`, edition 2021, ноль зависимостей. Файлы только в `batches/W3-B136/` (PASS 1: центральный `cargo test` — у оркестратора; локально проверялось `rustc --edition 2021 --test` в `/tmp`, бинарь/таргет в крейт не писался — 10/10 тестов, без предупреждений).

## API (done, диспатч реальный)

- `MenuEvent` (+ алиас `menuEvent_e`): `QM_GOTFOCUS=1` … `QM_IMRESIZED=6` (написание — как в оригинале), `ALL`/`as_i32()`/`from_i32()`.
- Типы колбэков verbatim: `EventCallback = unsafe fn(*mut CMenuBaseItem, *mut c_void)`; `VoidCallback = unsafe fn()`; `IhCallback`/`VoidIhCallback` — C++ member-pointer'ы `(CMenuItemsHolder::*)(void*)`/`()` сплющены в `unsafe fn(*mut CMenuItemsHolder, …)` (первый арг. — `this`=parent).
- `CallbackType`: `CB_OLD_EXTRA=0`, `CB_OLD_VOID=1`, `CB_IH_EXTRA=2`, `CB_IH_VOID=3` (C-приватный enum).
- `CEventCallback` (union `u` → enum-storage с `Option<fn>`, публичный `p_extra` как в C):
  - 6 конструкторов C++ → `new()`, `new_event(cb, ex)`, `new_void(cb)`, `new_ih(cb, ex)`, `new_void_ih(cb)`, `new_command(execute_now: c_int, sz)` + `Default`.
  - `is_set()` — C `operator bool()` (ненулевой слот текущего вида).
  - `call(p_self)` — C `operator()(CMenuBaseItem*)`: `CB_OLD_EXTRA→cb(pSelf,pExtra)`, `CB_OLD_VOID→voidCb()`, `CB_IH_EXTRA→cb(pSelf.Parent(),pExtra)`, `CB_IH_VOID→cb(pSelf.Parent())`. Реализован реально, тесты диспатчат все 4 вида.
  - `call_with_engine(p_self, &dyn EngineFuncs)` — командные события идут в trait-движок напрямую.
  - Присваивания (возвращают значение, как C `operator=`): `set_event`/`set_void`/`set_ih`/`set_void_ih`; `reset()` (C `Reset()`: `type=CB_OLD_EXTRA`, слот=null, **`pExtra`/`szName` не трогает — как в оригинале**); `assign_null()` сливает обе C-перегрузки `operator=(size_t)`/`operator=(void*)`.
  - `set_command(execute_now, sz)` — тернарник C verbatim (`!=0` → now), `p_extra = sz`.
  - Статики: `noop_cb` (+ `noop(extra)` + константа `NOOP_CB`), `cmd_execute_now_cb`, `cmd_execute_next_frame_cb`.
  - Геттеры: `callback_type()`, `as_event_callback`/`as_void_callback`/`as_ih_callback`/`as_void_ih_callback` (None при чужом виде); имя: `name_ptr()`/`set_name_ptr()`/`name_matches()` (аналог friend-доступа `CMenuItemsHolder` к `szName`).
- Макросы: `set_event_multi!(ev, |pSelf, pExtra| {…})`, `set_event!(ev, |pSelf, pExtra| expr)`, `declare_named_event_to_item_method!(Class, method, CbName)`, `declare_event_to_item_method!(Class, method)` — все покрыты тестами.
- Глобальный командный handler: `register_client_cmd_handler(Fn(bool,*const c_char))` / `clear_client_cmd_handler()` (thread_local, take/replace — реентерабельно).
- Тесты: 10 (значения enum'ов, все 4 вида диспатча, IH через parent, null-parent/null-pSelf no-op, operator= переключения типа, команда через trait и через глобальный handler, `Reset` не трогает `pExtra`, макросы).

## Stub / отличия от C++ (осознанные)

- `CMenuItemsHolder` — непрозрачный минимальный тип (dedup, см. ниже); методов holder'а здесь нет и не должно быть.
- Командные колбэки: в C это `EventCallback` с fn-identity; в Rust — внутренний variant `Command{execute_now}` (сравнение адресов fn-указателей между CGU ненадёжно). Снаружи эквивалентно: `callback_type()==CB_OLD_EXTRA`, `is_set()==true`, `as_event_callback()` отдаёт настоящий `cmd_execute_*_cb`, `call()` диспатчит в глобальный handler.
- Без зарегистрированного handler'а командный `call()` — no-op (в C вызов ушёл бы в движок; движка в крейте нет по построению).
- Пустой/`Reset()`-колбэк, null-`pSelf`, null-parent — no-op вместо UB/крэша оригинала (`u.cb=0` вызывался безусловно).
- Конструктор `CEventCallback(int, const char*)` в C не инициализирует `szName` (мусор); здесь null.
- Макрос `SET_EVENT` требует явных имён параметров `|pSelf, pExtra|` (гигиена `macro_rules!`); C-ветка `MY_COMPILER_SUCKS` (typedef-struct) и касты `MenuCb`/`VoidCb` не портированы — вместо них `new_ih`/`set_ih`/`new_void_ih`/`set_void_ih`.

## NEEDS (dedup / интегратору)

- **dedup**: `CMenuBaseItem` (реальный — `controls/BaseItem.h`, поле `m_pParent`), `CMenuItemsHolder` (реальный — `controls/ItemsHolder.h`), trait `ItemParent` (реальный `CMenuBaseItem::Parent()`/`Parent<T>()`), trait `EngineFuncs` (реальный `EngFuncs::ClientCmd(bool, char*)` из `Utils.h`). При интеграции заменить на настоящие типы; заодно решить представление parent'а (сейчас сырой `*mut`) и форму IH-колбэков (сейчас `fn(*mut Holder, …)`).
- Команды распознаются `call_with_engine` только если созданы через `new_command`/`set_command`. Ручное `set_event(CEventCallback::cmd_execute_now_cb)` туда не попадёт — для таких путей регистрировать `register_client_cmd_handler` (вызов с UI-потока; handler thread_local).
- `p_extra: *mut c_void` публичен, как в C: жизненный цикл extra-объектов и командных строк — на интеграторе (в C это `const char*` из RES/статик).
- Имя события (`szName`): в C его пишет `CMenuItemsHolder::RegisterNamedEvent` (другой батч); здесь только `set_name_ptr`/`name_matches` (null != null).
- Счётчики C++ методов: 6 конструкторов + `operator bool` + `operator()` + 6 `operator=` (2 null-перегрузки слиты в 1) + `Reset` + `SetCommand` + `NoopCb` + 2 командных статика = 19; в Rust покрыты все (null-пара — одна функция).

## MAINUI MENU (2026-12-19, аудит)

Аудит против `EventSystem.h/.cpp`: REAL диспатч 4 видов колбэков
(old/void/IH/void-IH + command). Заглушки: без зарегистрированного
handler'а командный `call()` no-op (движка в крейте нет); null-parent/
null-self — no-op вместо UB; `CMenuItemsHolder` непрозрачный dedup.
Интегратор: `register_client_cmd_handler` → `EngFuncs::ClientCmd` (W3-B135);
parent-*mut на настоящий ItemsHolder (B156 — вне scope, фасад B127 не
зависит).
Тесты: `10 passed; 0 failed; 1 ignored` (baseline).

