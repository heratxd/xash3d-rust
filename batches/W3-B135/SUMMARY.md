# W3-B135 — xash3d/mainui/enginecallback_menu.h

Порт одного заголовка (309 строк) в Rust, без зависимостей
(`crates`: package `w3_b135`, edition 2021, только `src/lib.rs`).

Оригинал — класс `EngFuncs` (строки 33–293): статические C++-обёртки
меню над глобальными таблицами `engfuncs` (`ui_enginefuncs_t`) и
`textfuncs` (`ui_textfuncs_t`), плюс макросы строк 296–307. Самих
определений таблиц в файле нет — они приходят через
`extdll_menu.h` → `engine/menu_int.h` (канонический порт — `w2_b005`).

## API

Типы (dedup, локально, `integrator: dedup` — свести с каноническими):

- Скаляры/алиасы (6): `byte = u8` (`extdll_menu.h:79`), `HIMAGE = c_int`
  (`menu_int.h:23`), теги `wrect_s`, `cvar_s`, `netadr_s`, `con_nprint_s`.
- Полные layout-копии (5): `wrect_t` (16 байт), `cvar_t`, `GAMEINFO`,
  `netadrtype_t` + `netadr_t` (20 байт), `con_nprint_t`.
- Минимальные layout-копии из `Primitive.h` (2): `Point { x, y }`,
  `Size { w, h }` (только поля + `new`, C++-операторы не портированы).
- Opaque-заглушки, только за указателями (3 пары): `cl_entity_s/t`,
  `ref_params_s/t`, `ref_viewpass_s/t` — `_private: [u8; 0]`.
- Таблицы (2, полные копии из `menu_int.h`, канон — `w2_b005`):
  `ui_enginefuncs_t` — 81 поле `Option<unsafe extern "C" fn(..)>`
  (вкл. вариадики `Con_Printf/Con_DPrintf/Con_NPrintf/Con_NXPrintf`,
  `pfnHostError`), `ui_textfuncs_t` — 4 поля. `#[repr(C)]`, порядок
  и имена полей как в C, `None` = NULL.
- Алиас ветки `NEW_ENGINE_INTERFACE` (строки 25–31): в дереве не
  определён, портирована else-ветка —
  `ref_menu_params_t = ref_params_t`, `ref_menu_params_s = ref_params_s`,
  константа `REF_MENU_PARAMS_IS_REF_PARAMS = true`.
- Глобалки (2): `pub static mut engfuncs: ui_enginefuncs_t`,
  `pub static mut textfuncs: ui_textfuncs_t` (zero-init = все NULL,
  как статики класса в C++).

Класс `EngFuncs` (unit struct, ассоциированные `unsafe fn`) —
100 объявлений методов с перегрузками, 86 уникальных имён:

- Реализованы обёртками над полями таблицы (89): все image
  (`PIC_Load` ×2, `PIC_Free/Width/Height/Size`, `PIC_Draw*` — 16
  вариантов, `PIC_EnableScissor/PIC_DisableScissor`), cvar
  (5), command (6), sound (1), cinematic (`PrecacheLogo`,
  `GetLogoWidth/Height/Length` — 4), text (`SetConsoleDefaultColor`,
  `DrawConsoleString_point` — 2), custom rendering (5), misc (2),
  gameinfo (3), parse (3), keyfuncs (9), mem (2), info (7),
  launcher (6, вкл. `StopBackgroundTrack` = `pfnPlayBackgroundTrack(NULL,NULL)`),
  new-0.75 (7: `RandomFloat/RandomLong/SetCursor/IsMapValid/
  ProcessImage/CompareFileTime/GetModeString`), `EnableTextInput` (1).
- Перегрузки C++ → суффиксы Rust: `PIC_Load_flags` (строка 39),
  `PIC_Draw{Holes,Trans,Additive}_xy` (61–67),
  `*_point_size` (70–76), `*_point` (78–84), `DrawConsoleString_point`
  (145). Основная сигнатура — без суффикса. Дефолты C++ (`flags=0`,
  `prc=NULL`, `alpha=255`, `gamedironly=0`, `pLength=0`,
  `topColor/bottomColor=-1`, `a=255`) стали обязательными параметрами.
- `COM_SaveFile` / `DeleteFile` (2): else-ветка оригинала — всегда `0`
  (полей `COM_SaveFile/COM_RemoveFile` в локальной таблице из
  `menu_int.h` нет; NEW-ветка задокументирована).
- `EnableTextInput` (строка 285): FWGS-ветка — вызов только если
  поле не NULL (единственная NULL-проверка, как в оригинале);
  ветка `XASH_DISABLE_FWGS_EXTENSIONS` — пустой no-op, в коде не активна.
- Decl-only стабы `todo!()` (11): `PIC_Set`, `FillRGBA`, `DrawLogo`,
  `DrawCharacter`, `DrawConsoleString` (xy), `DrawSetTextColor`,
  `ConsoleStringLen`, `ConsoleCharacterHeight`, `UtfProcessChar`,
  `UtfMoveLeft`, `UtfMoveRight`. Тела — `mainui/EngineCallback.cpp`
  (строки 20–94), зависят от `uiStatic`, `g_FontMgr`, `Con_Utf*` —
  вне этого заголовка.

Макросы оригинала (строки 296–307):

- `MALLOC!(x)` / `CALLOC!(x, y)` / `FREE!(x)` — `macro_rules!`
  (`#[macro_export]`) с `file!()`/`line!()` как `__FILE__/__LINE__`.
- `CL_IsActive()` — free `unsafe fn -> bool`
  (`ClientInGame() != 0 && GetCvarFloat("cl_background") == 0.0`).
- `Host_Error`, `Con_DPrintf`, `Con_NPrintf`, `Con_NXPrintf`,
  `Con_Printf` — акцессоры `EngFuncs::*() -> Option<variadic fn>`
  (в C это разыменование поля таблицы).

SAFETY: все обёртки `unsafe`. Вызывающий гарантирует инициализацию
таблиц движком и валидность/NUL-терминированность указателей.
NULL-поле таблицы → panic с именем поля (в C++ это вызов NULL).

Тесты (2, inline): layout таблиц (`size = 81/4 × указатель`,
оффсеты `Con_Printf`/`pfnGetModeString`/`pfnUtfMoveRight`, размеры
`wrect_t`/`netadr_t`/`Point`/`Size`) и один dispatch-тест на
фейковых колбэках (установка в глобалку: `PIC_Load_flags` передаёт
NULL/0, `PIC_Size`, `PIC_Draw_point` → (-1,-1), `RandomFloat`,
`CL_IsActive` обе ветки, `EnableTextInput` NULL-no-op + вызов,
`MALLOC!`, else-ветки `COM_SaveFile/DeleteFile`).

## NEEDS

- Таблицы `ui_enginefuncs_t` (81) / `ui_textfuncs_t` (4) и типы
  `byte, HIMAGE, wrect_t, cvar_t, GAMEINFO, netadr_t, con_nprint_t,
  Point, Size, cl_entity_s, ref_params_s, ref_viewpass_s` — dedup:
  при склейке заменить каноническими (для таблиц — `w2_b005`).
- 11 decl-only методов — `todo!()`-стабы: тела живут в
  `xash3d/mainui/EngineCallback.cpp` и тянут `BaseMenu.h`/`Utils.h`
  (`uiStatic`, `g_FontMgr`, `UI_DrawString`, `PackRGBA`, `Con_Utf*`);
  порт того файла — отдельный батч, тогда стабы заменить телами.
- При поднятии `NEW_ENGINE_INTERFACE`: `ref_menu_params_*`
  переадресовать на `ref_viewpass_*` (заглушка уже есть),
  `COM_SaveFile/DeleteFile` начнут звать поля `COM_SaveFile` /
  `COM_RemoveFile` — их нет в текущем `menu_int.h`, таблицу придётся
  расширять по новому интерфейсу движка.
- При поднятии `XASH_DISABLE_FWGS_EXTENSIONS`: `EnableTextInput`
  становится пустым no-op (строка 288), `textfuncs` не нужен.
- Расхождения оригинала сохранены как есть: `RandomLong(int,int)`
  при табличном `long(long)`; `GetCvarString/CmdArgv/CmdArgs`
  возвращают `*const` при табличных `*mut`; `UtfMoveLeft/Right`
  принимают `const char*` при табличном `char*`; закомментированный
  `HostError` (строка 168) не портирован (есть акцессор поля).
- PASS 1: `cargo test` не запускался — проверка на оркестраторе.

## MAINUI MENU (2026-12-19, закрыты 11 todo! EngineCallback тел)

Было: 11 `todo!` decl-only стабов. Стало: тела по
`xash3d/mainui/EngineCallback.cpp:20-94`.
- `PIC_Set`/`FillRGBA`: `a *= alphaFactor` при `enableAlphaFactor` → `pfn*`.
- `DrawLogo`: подавлен при включённом факторе, иначе `pfnDrawLogo`.
- `DrawCharacter`: прямой форвард (фактор не трогает ulRGBA).
- `DrawSetTextColor`: `color = PackRGBA` в static `ENG_TEXT_COLOR`.
- `DrawConsoleString`: бокс до края экрана, `GetFontTall`, `QM_TOPLEFT`,
  через `ENG_FONT_MGR`; без бекенда — 0.
- `ConsoleStringLen`/`ConsoleCharacterHeight`: `GetTextSize`/`GetFontTall`;
  без бекенда — (0,0)/0.
- `UtfProcessChar/MoveLeft/MoveRight`: порт `Con_Utf*` из Utils.cpp:435-555
  (состояние в статиках `CON_UTF_M/K/UC`).

Интегратор-спека (новые pub, сигнатуры дословно):
```rust
pub struct EngCallbackUiState { pub enable_alpha_factor: bool, pub alpha_factor: f32,
    pub h_console_font: c_int, pub screen_width: f32, pub screen_height: f32 }
pub static mut ENG_CALLBACK_UI: EngCallbackUiState;   // зеркало uiStatic (W3-B127)
pub static mut ENG_TEXT_COLOR: u32;                    // file-static color, :50
pub trait EngFontManager {
    fn get_font_tall(&mut self, font: c_int) -> c_int;
    fn get_text_size(&mut self, font: c_int, text: *const c_char, wide: *mut c_int, tall: *mut c_int);
    fn ui_draw_string(&mut self, font: c_int, x: c_int, y: c_int, w: c_int, h: c_int,
        text: *const c_char, col: u32, char_h: c_int, justify: u32, flags: u32) -> c_int;
}
pub struct NullEngFontManager;                         // tall 0, size (0,0), draw 0
pub static mut ENG_FONT_MGR: Option<*mut dyn EngFontManager>;
pub unsafe fn set_eng_font_manager(mgr: *mut dyn EngFontManager);
pub unsafe fn clear_eng_font_manager();
pub const fn pack_rgba_cb(r: c_int, g: c_int, b: c_int, a: c_int) -> u32;
pub fn scale_alpha_cb(alpha: c_int, enable: bool, factor: f32) -> c_int;
pub fn con_utf_process_char(input: c_int) -> c_int;
pub fn con_utf_move_left(s: *const c_char, pos: c_int) -> c_int;
pub fn con_utf_move_right(s: *const c_char, pos: c_int, length: c_int) -> c_int;
pub fn con_utf_reset();
// EngFuncs::PIC_Set(HIMAGE,c_int,c_int,c_int,c_int) / FillRGBA(..) /
// DrawLogo(*const c_char,f32,f32,f32,f32) / DrawCharacter(..) /
// DrawConsoleString(c_int,c_int,*const c_char)->c_int /
// DrawSetTextColor(c_int,c_int,c_int,c_int) /
// ConsoleStringLen(*const c_char,*mut c_int,*mut c_int) /
// ConsoleCharacterHeight()->c_int / UtfProcessChar/MoveLeft/MoveRight
```
Примечание безопасности: `CON_UTF_*` — process-global статикс как в C++
(не thread-local; у W3-B144 thread-local вариант — dedup у интегратора).
Тесты: `3 passed; 0 failed; 0 ignored` (baseline 2 + 1 recording:
alpha-scale/logo-suppress/character/color/font-geometry/UTF).

## REMAINING audit+fix (2026-12-19)

Инвентарь: `grep todo!/unimplemented! src` = 0 (до правок тоже 0).
Закрыто: `CON_UTF_M/K/UC` (три `pub static mut`, process-global без
синхронизации) → один `static CON_UTF_STATE: Mutex<ConUtfState>` +
`con_utf_state()`; `con_utf_process_char`/`con_utf_reset` — та же
C-логика под локом (в C++ конкурентные вызовы — UB, здесь сериализация).
Старые публичные статикс удалены — интегратору: на склейке брать этот
вариант (W3-B144 после этой правки зеркалит его global-Mutex; его
`UtfProcessor` остаётся локальным декодером для `color_str_len`).
Осталось (интегратор): `ENG_FONT_MGR`/uiStatic/globals таблицы —
контракты трейтов, тел движка здесь нет по построению батча.
Проверка: `CARGO_TARGET_DIR=/tmp/opencode/rt-b135rem2 cargo test` —
`3 passed; 0 failed; 0 ignored` (+0 doc).

