# W3-B171 — FontRenderer.h → Rust (PASS 1, файлы только)

Источник: `xash3d/mainui/font/FontRenderer.h` (112 строк; `.cpp` нет — `Create()` определён в `font/FontManager.cpp:475`).
Крейт: `batches/W3-B171/`, package `w3_b171`, edition 2021, **zero deps**, `src/lib.rs`.

## API done

- `HFont = i32` (`typedef int HFont`) — канонический тип этого батча; копии в W3-B127/W3-B134/W3-B146 помечены там как dedup от FontRenderer.h, при сведении заменить этим.
- `EFontFlags` — struct-обёртка над `i32` (C++ plain-int enum): `FONT_NONE=0, FONT_ITALIC=1, FONT_UNDERLINE=2, FONT_STRIKEOUT=4` (crate-константы `i32` + `EFontFlags::NONE/ITALIC/UNDERLINE/STRIKEOUT`), `bits()`, `from_bits()` без проверки битов, `contains()`, `is_empty()`, `BitOr/BitOrAssign/BitAnd`.
- Константы размеров: `UI_CONSOLE_CHAR_*` 9×18, `UI_SMALL_CHAR_*` 10×20, `UI_MED_CHAR_*` 13×26, `UI_BIG_CHAR_*` 20×40 (`25×50` под фичей `cs16client` ← `#ifdef CS16CLIENT`).
- `EFontSizes` (`#[repr(i32)]` enum): `QM_DEFAULTFONT=0, QM_SMALLFONT=1, QM_BIGFONT=2, QM_BOLDFONT=3` (под фичей `client_dll` ← `#ifdef CLIENT_DLL` сдвиг +1: 1,2,3,4); `QM_LIGHTBLUR=+4, QM_HEAVYBLUR=+5` только под фичей `mainui_render_picbutton_text`. Методы `as_i32()`, `from_i32()` (неизвестное → `None`), `From<EFontSizes> for i32/HFont` — конверсия нужна вызовам `SetHandleNum(QM_*)` и `font = fs + 1` (`BaseItem.cpp:102`).
- `CFontBuilder` — все inline-методы заголовка 1-в-1, порядок полей как в C, сеттеры возвращают `&mut Self` (цепочки C++):
  - `new(name: &str, tall, weight)` — ctor: `flags=FONT_NONE, blur=scanline_offset=outline_size=0, force_handle=-1`; имя копируется в owned `String` (`const char*`).
  - `set_blur_params(blur, brighten)` + `set_blur_params_default(blur)` (C++-дефолт `brighten=1.0f`).
  - `set_outline_size(n)` + `set_outline_size_default()` (C++ `SetOutlineSize()` → `1`, реальный вызов в FontManager.cpp:99).
  - `set_scanline_params(offset, scale)` + `set_scanline_params_default()` (C++-дефолты `2 / 0.7f`).
  - `set_flags(i32)` — сырой `int`, как в C++.
  - `set_handle_num(HFont)` — private friend-метод C++; в Rust `pub` с пометкой «restricted only for FontManager» + хелпер `set_handle_num_from_font_size(EFontSizes)` под неявную enum→int конверсию в FontManager.cpp:75-95.
  - `create(&mut dyn FontCreator) -> HFont` — делегирует снапшот [`FontCreateParams`] за трейт; аргументы снапшота в порядке вызовов `font->Create(name, tall, weight, blur, brighten, outline, scanlineOff, scanlineScale, flags)` (FontManager.cpp:503/511) + `force_handle`.
  - Геттеры всех полей (`name/tall/weight/flags/blur/brighten/outline_size/preferred_type/scanline_offset/scanline_scale/force_handle`).
- Трейт `FontCreator::create_font(&FontCreateParams) -> HFont` + записывающий `RecordingFontCreator` (в `default()` возвращает `-1` — как фейл C++-Create).
- 9 юнит-тестов в `lib.rs` (проверены на копии крейта в /tmp: default, `--all-features`, `client_dll+cs16client` — везде 9/9 ok; центральный cargo test по-прежнему за оркестратором).

## Stub / dedup (зависимости локально, помечены `dedup` в коде)

- Движок за трейтом: вся реализация `CFontBuilder::Create()` из `FontManager.cpp:475-534` (выбор backend `CFreeTypeFont/CStbFont/CWinAPIFont/CBitmapFont` по дефайнам, fallback на `"Bitmap Font"`, `UploadTextureForFont`, `Sys_DoubleTime`/`Con_DPrintf`, поиск дубля `IsEqualTo`, вставка по `m_hForceHandle`, возврат `index+1`/`-1`) — это территория батча FontManager, здесь только шов `FontCreator` + снапшот `FontCreateParams` (Rust-адаптер вместо `&CFontBuilder`: поля билдера private).
- `HFont` в этом крейте — оригинал, не dedup; dedup-копии лежат в чужих батчах (B127/B134/B146).

## NEEDS (для сведения в общий крейт)

- Реальный `CFontManager::Create` как импл `FontCreator`: `g_FontMgr` (список `CBaseFont*` + `AddToTail/InsertBefore/FastRemove`), backend-выбор по дефайнам → фичи/конфиг, `Sys_DoubleTime`, `Con_DPrintf`.
- **Quirk, Repair: NO**: ctor C++ не инициализирует `m_fBrighten`/`m_fScanlineScale`/`m_iPreferredType` (мусор; при этом `m_iPreferredType` никем в дереве не пишется и в `CBaseFont::Create` не передаётся). В Rust — `0.0/0.0/0`. Нужно решение оркестратора: оставить нули или инициализировать дефолтами сеттеров (`1.0 / 0.7`) — поведение отличается от любого конкретного запуска C++.
- Null-имя шрифта (`const char* = NULL`) в Rust не представимо (`&str`); если понадобится — `Option<&str>` в ctor, но в дереве вызовов null нет.
- Фичи `cs16client/client_dll/mainui_render_picbutton_text` должны совпасть с глобальным конфигом сборки движка при сведении (как C-дефайны), иначе значения `UI_BIG_CHAR_*` и `QM_*` разойдутся с остальными батчами.
- Friend-ограничение `SetHandleNum` в Rust не enforced (метод `pub`): при сведении — либо `pub(crate)` после объединения с FontManager в один крейт, либо оставить док-пометку.
