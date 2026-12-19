# W3-B205 — ScriptMenu.cpp -> Rust

Источник: `xash3d/mainui/menus/dynamic/ScriptMenu.cpp` (367 строк).
Крейт: `batches/W3-B205/` (`w3_b205`, edition 2021, zero deps, `src/lib.rs`).

## API done (дословно из C++)

- Константы: `ART_BANNER_SERVER`/`ART_BANNER_USER`, `IGNORE_ALREADY_USED_CVARS`,
  скриптовые пути `settings.scr`/`user.scr` из `UI_LoadScriptConfig`.
- `CMenuScriptConfigPage` — ctor (`SetRect(360,230,660,440)`, padding 16,
  height 0, `wrap_cursor=false`), `IsItemFits` (`>= size.h` — не влезает),
  `PrepareItem` (coord `(0, height)`, сдвиг `h+padding`), `Save` = `WriteCvar`
  по всем предметам.
- `CMenuScriptConfig` — ctor `"ScriptConfig"`, `_Init` под гардом `WasInit`:
  `background`, `banner`, кнопки Done (`PC_DONE` -> `SaveAndPopMenu`) и
  `GameUI_Cancel` (`PC_CANCEL` -> `Hide`); при `m_pVars == NULL` — выход.
  `pageSelector` rect `(780,180,160,32)`; первая страница rect
  `(340,255,660,500)` + `Show`, последующие — `(340,255,660,440)` + `Hide`
  (у второй и далее сброс флагов без `QMF_MOUSEONLY` — как в C).
  Построение editable по `var->type`: `T_BOOL`->CheckBox/`CVAR_VALUE`,
  `T_NUMBER`->Spin (`-1` -> `-9999`/`9999`, шаг 1), `T_STRING`->Field
  (`iMaxLength = CS_SIZE`)/`CVAR_STRING`, `T_LIST`->Spin с моделью списка +
  list-колбэки, `T_NONE`->`continue`; пропуск `hostname`/`sv_password`/
  `maxplayers` без учёта регистра; не-bool размеры `(300,32)`, `QMF_NOTIFY`,
  `szStatusText = L(desc)`, `QM_SMALLFONT`, `LinkCvar`, сброс
  `GRAYED|INACTIVE|MOUSEONLY`, `Show`; пагинация через `IsItemFits`;
  в конце `pageSelector.Setup(1, pages, 1)`, значение 1.
- `ListItemCvarWriteCb`/`ListItemCvarGetCb` — свободные функции:
  write = запись `entry[entryNum].flValue`, get = поиск индекса по
  `GetCvarFloat` (нет совпадения — значение не тронуто).
- `SetScriptConfig(path, earlyInit)`: кеш по пути без учёта регистра при
  живых `m_pVars`, `CSCR_FreeList` старого, загрузка нового; пустой
  результат = `NULL`-голова (`vars=None`, `IsAvailable=false`, кеш молчит).
  Блок `#if 0` про `earlyInit` не портирован (мёртв в оригинале).
- `FlipMenu`: `selector-1`, старая страница `Hide`, новая `Show`
  (вне диапазона — guard no-op вместо C-UB).
- `SaveAndPopMenu`: `Save()` по страницам по порядку, затем скрытие;
  `activate_button` диспетчит Done/Cancel.
- Статики -> `ScriptMenus { server, user }` + глобал `script_menus()`;
  `UI_AdvServerOptions_Menu`/`UI_AdvUserOptions_Menu` (баннеры, заголовки,
  `Show`), `UI_LoadScriptConfig`, `UI_Adv*_IsAvailable`.
  Сохранён баг оригинала (ScriptMenu.cpp:341): серверное меню ставит
  `sz_name = "Server Options"` пользовательской инстанции.

## API stub (dedup, локально в этом файле — НЕ настоящие кросс-крейтовые типы)

Помечены `dedup` в коде: данные `CFGScript.h` — `CvarType`, `ScrVarDef`,
`ScrVarKind` (union number/list), `ScrVarList`, `ScrVarListEntry`,
`ScrVarNumber`; трейты `EngineFuncs` (`CvarSetValue`/`CvarSetString`/
`GetCvarFloat`/`GetCvarString`) и `ScriptLoader`
(`CSCR_LoadDefaultCVars`/`CSCR_FreeList`); виджеты `CMenuEditable`
(+ `EditableKind`, `CvarLinkType`, `CharSize`), `SpinControlState`,
`BannerBitmap`, `MenuButton`, `FrameworkItem`, `Rect`, `Size`;
константы `CS_SIZE`(64), `QMF_*` (BIT 1/2/7/9), `PC_CANCEL`(14), `PC_DONE`(19).

## NEEDS (на дедуп у оркестратора)

- Свести dedup-типы с соседними крейтами: `EngineFuncs`/`ScriptLoader`
  (≈ общий engine/loader трейты, `CFGScript`-крейт), `ScrVar*`-семейство
  (реальный парсер `CFGScript.cpp` — отдельный батч), `CMenuEditable`/
  `SpinControlState`/`BannerBitmap`/`MenuButton`/`FrameworkItem`/`Rect`/`Size`
  и константы `QMF_*`/`PC_*`/`CS_SIZE` с прочими меню-крейтами.
- Размер чекбокса не задан (в C — дефолт `CMenuCheckBox` из своего крейта;
  здесь `(0,0)`, пагинация bool-предметов от этого зависит).
- `L("...")`/`L(desc)` — lookup по тем же ключам снаружи; `onCvarChange` и
  immediate-write из `Editable.cpp` не моделируются.
- UB-границы C заменены guard-ами: list-write за концом списка, `FlipMenu`
  вне диапазона страниц.

## Counts

- Файлов: 3 (Cargo.toml, src/lib.rs, SUMMARY.md)
- Публичных API: 12 констант + 22 типа/трейта + 8 функций
  (2 list-колбэка, `script_menus`, 5 `UI_*`)
- Тестов: 12 (`#[cfg(test)]` в lib.rs, локально зелёные)
- dedup-типов: 20 (+ 2 трейта) и 8 констант deps
- Зависимостей crate: 0

## DEDUP wave2F

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`; сам `xtypes` не правился).

- **Заменено (2)**: `Size { w, h: i32 }` и плоский `Rect { x, y, w, h }` → канон `Rect { pt, sz }` (`pub use xtypes::{Rect, Size};` на месте бывшего `Rect`). `Point` в файле нет (единственный батч выборки только с `Size`). Вызовы `Rect::new(x, y, w, h)` без изменений; локальный `Rect::set(x, y, w, h)` удалён как канон-тождественный — вызовы `self.rect.set(x, y, w, h)` у обёрток (2 места, текст не менялся) теперь резолвятся в канон.
- **Flat → pt/sz**: `self.rect.h` → `self.rect.sz.h` в `is_item_fits` (1 место). Других плоских доступов к `Rect` в файле нет.
- **Оставлено локально**: ничего сверх канона — у `Size` методов не было вовсе, у `Rect` только канон-`new`/`set`.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup2f-W3-B205 cargo test`): `test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`). Baseline до миграции — тот же счётчик 12.
