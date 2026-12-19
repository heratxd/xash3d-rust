# W3-B153 — xash3d/mainui/controls/Editable.cpp (153) + Editable.h (95)

Порт `CMenuEditable` — базовой привязки контрола главного меню к cvar движка.
Важно: курсора/редактирования текста в этом файле НЕТ (это не TextBox);
здесь только синхронизация «движок <-> значение контрола».

## API (реальная логика, всё портировано дословно по потоку вызовов)

- `MenuEditable` (C++ `CMenuEditable`, поле `base: CMenuBaseItem` — dedup):
  - `new()/Default`, геттеры `cvar_name() -> Option<&str>` (в C++ — `const char*`, NULL до LinkCvar),
    `cvar_value()`, `cvar_string()`, `cvar_type()`, плюс `original_string()`/`original_value()`
    (protected в C++);
  - `link_cvar(name, ty, engine)` — имя (owned clone), тип, force=true → `update_cvar` → force=false;
  - `link_cvar_name_only(name)` — приватный виртуальный шорткат базового класса; в C++ тело пусто
    (`assert(("..."))` — указатель на литерал, всегда true). No-op;
  - `reload(engine)` — `update_cvar`, только если имя задано (`Some("")` тоже считается заданным);
  - `set_cvar_value/set_cvar_string` — внутреннее значение; `onCvarChange` безусловно
    (строка: копирование только при изменении содержимого, обрезка до 63 байт; float: проверки нет);
    при `b_update_immediately` — сразу `write_cvar`;
  - `set_original_string/set_original_value` — текущее = эталон = новое, затем `SetCvar*`
    (поэтому `onCvarChange` срабатывает ещё раз);
  - `update_cvar(engine)` — `onCvarGet` (если задан) перехватывает чтение и форсит
    `haveUpdate=false` (FIXME из C++ сохранён); иначе чтение движка по типу,
    force/несоответствие эталона → `set_original_*` + `haveUpdate`; в конце `update_editable`;
    `force_update` внутри не сбрасывается;
  - `reset_cvar` (откат к эталону), `discard_changes` (= reset + write), `write_cvar`
    (`onCvarWrite` перехватывает запись, движок не трогается; иначе запись по типу).
- Колбэки-поля (публичные, как в C++): `on_cvar_write`, `on_cvar_change`, `on_cvar_get`
  — `Option<Box<dyn FnMut(&mut MenuEditable)>>` (dedup: минимальная форма `CEventCallback`);
  `None` ≡ пустой колбэк. Плюс `on_update_editable` — замена чисто виртуального
  `UpdateEditable()` и трейт `EditableDerived` + `set_derived(d)` для производных классов.
- `#[repr(i32)] enum CvarType { CvarString=0, CvarValue=1 }` + константы `CVAR_STRING`/`CVAR_VALUE`
  (dedup-имена из Editable.h:34-38), дефолт — STRING.
- `pub const CS_SIZE = 64` (dedup из Utils.h:188).
- `trait CvarEngine` (`get_cvar_string/get_cvar_float/set_cvar_string/set_cvar_value`) —
  локальный порт `EngFuncs::GetCvarString/GetCvarFloat/CvarSetString/CvarSetValue`; движок
  передаётся параметром. `NoopCvarEngine` — пустая реализация.
- С-free функции `write_cvar_cb`/`discard_changes_cb`/`reset_cvar_cb`/`update_cvar_cb` —
  аналоги `DECLARE_EVENT_TO_ITEM_METHOD` (Editable.h:74-77); движок вместо `pExtra`.
- Тесты: 15 шт. (дефолты, link string/float, update no-change/change, точное float-сравнение,
  перехват onCvarGet, обрезка CS_SIZE в т.ч. мультибайт, безусловный onCvarChange,
  immediate-write, перехват onCvarWrite, reset/discard, reload, link_cvar_name_only,
  set_derived + *_cb-хелперы, границы truncate).

Стабы: нет (вся логика C++ перенесена); только внешние зависимости вынесены в трейты/колбэки.

## NEEDS

- `bUpdateImmediately` в C++ нигде не инициализируется (grep по дереву: только объявление
  и два чтения) — в C++ неопределённое значение. Здесь `false` по умолчанию; интегратору,
  если нужны прежние инициализации производных, — выставить явно.
- `CEventCallback` сведён к `Box<dyn FnMut(&mut MenuEditable)>` (dedup с портом EventSystem
  W3-B136): формы с `pExtra`, командные (`SetCommand`) и IH-колбэки не воспроизводятся.
  При интеграции свести с каноническим `CEventCallback`.
- `CMenuBaseItem` — пустая dedup-заглушка (реальная — `controls/BaseItem.h`, другой батч):
  заменить на канонический тип; поля базы Editable не использует.
- `CS_SIZE` — dedup-константа из `Utils.h`; при интеграции оставить одну каноническую.
- Отклонения ради безопасности Rust (семантика та же): обрезка строк по границе символа
  UTF-8 вместо байтовой (C мог разрезать мультибайт); отсутствие имени cvar → вызовы движка
  с `""` вместо NULL-указателя (в C — UB-угол); имя хранится owned-`String` вместо
  заимствованного `const char*`; сравнение «изменилась ли строка» — по содержимому вместо
  сравнения указателей (в C практически всегда true; наблюдаемо эквивалентно).
- Реальный `CvarEngine` над `EngFuncs` — на стороне интегратора (здесь только трейт + Noop).
- Тесты (PASS 1): файлы только записаны, `cargo test` не запускался — проверка на стороне оркестратора.

## DEDUP wave2

- Итог: **none**.
- Типов `Point`/`Size`/`Rect` в батче нет (ни определений, ни использований) — мигрировать нечего, только добавлена зависимость `xtypes`.
- В `Cargo.toml` добавлена зависимость `xtypes = { path = "../../xash3d-rs/xtypes" }`.
- Проверка: `CARGO_TARGET_DIR=/tmp/opencode/dedup2b-W3-B153 cargo test` — `15 passed; 0 failed` (+ doc-tests 0).

## FULL MENU (2026-12-19)

Аудит против `controls/Editable.cpp/.h`: REAL `CMenuEditable` (link_cvar/update_cvar force, onCvarGet/Write перехваты, CS_SIZE=64 обрезка, reset/discard). Стабов нет (внешнее — трейты/колбэки `Box<dyn FnMut>`).

Изменений нет (аудит-only): главное меню cvar-привязок не имеет (CheckBox/Field — экраны настроек).

Тесты: `15 passed; 0 failed; 0 ignored` (baseline, `CARGO_TARGET_DIR=/tmp/opencode/rt-b153menu2 cargo test`).

Спека для W3-B127: свести `CEventCallback`-минимум с каноническим EventSystem (B136); `CvarEngine` поверх `UiBackend::get_cvar_*`. Для W2-B019: не нужен.
