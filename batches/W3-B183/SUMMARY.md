# W3-B183 — Credits.cpp → Rust (PASS 1, файлы только)

Источник: `xash3d/mainui/menus/Credits.cpp` (242 строки).
Крейт: `batches/W3-B183/`, package `w3_b183`, edition 2021, **zero deps**, `src/lib.rs`.

## API done — 8/8 методов + 4/4 free-функции, всё реальное

- `CMenuCredits::new()` — база `CMenuBaseWindow("Credits")`, поля — нули статического синглтона; деструктор `delete buffer` ≡ drop `Option<Vec<u8>>`.
- `_init()` (через `init(eng)`) — загрузка `credits.txt` только при `buffer == NULL`; разбор в строки; нет файла/`count==0` → `UI_CREDITS_DEFAULT` (3 строки); `startTime = time*1000+500`, `showTime = bound(1000, strlen(last)*1000, 10000)`, `fadeTime=0`, `active=true`. Нюанс оригинала сохранён: отсутствующий файл оставляет `buffer=None` → следующий `_Init` перечитает, пустой файл → `Some(vec![])` → не перечитает.
- `parse_credits_bytes(data)` — порт цикла Credits.cpp:159-194: доклеивание `\r` без trailing `\n`/`\r`, безусловное второе `*p++=0` после `\r` (CRLF и дословный quirk одиночного `\r`, съедающий первый байт следующей строки — есть тест). Отличия только там, где C выходил за буфер: остановка по концу данных вместо `--count==0`/мусорного хвоста и кап `UI_CREDITS_MAXLINES=2048` строк (в C `index[++numLines]=0` при ≥2048 строк писала за `index[2048]`).
- `draw(eng)` — дословно: фон при `CL_IsActive && !finalCredits`, `speed = 32*(768/ScreenHeight)`, `h` через `scale_h` (аналог `UI_ScaleCoords(NULL,NULL,NULL,&h)`), `y` от `ScreenHeight - (time*1000-startTime)/speed` (float, усечение как в C); пропуск невидимых строк `y<=-h`, кроме последней; последняя при `y<(ScreenHeight-h)/2` ставит `fadeTime` и рисуется по центру цветом `UI_FadeAlpha(fadeTime, showTime)` с `ETF_SHADOW|ETF_FORCECOL`, остальные — `uiColorWhite` с `ETF_SHADOW`, всё `QM_CENTER` и `hDefaultFont`; конец (`y<0 && UnpackAlpha(color)==0`) → `active=false`, финальные → `HostEndGame(title)`, обычные → `Hide()`.
- `show(eng)` — база + `KEY_SetDest(KEY_GAME)`; `hide()`; `draw_animation() -> true`; `key_up() -> true` всегда; `key_down()` — `true`, финальные не прерывает, обычные гасит (`active=false`).
- Free: `ui_credits_menu` (=Show), `ui_final_credits` (Init+VidInit+Reload, `active=true`, `finalCredits=true`, без окна), `ui_credits_active` (`active && finalCredits`), `ui_draw_final_credits` (Draw только при active-final).
- Хелперы `dedup`: `ui_fade_alpha` (Utils.cpp:324-352 дословно, включая `starttime==0 → 0xFFFFFFFF` и `time>=endtime → 0x00FFFFFF`), `unpack_alpha`/`pack_rgba`, `bound`.
- Аксессоры: `credits()/num_lines()/start_time()/show_time()/fade_time()/active()/final_credits()/has_buffer()/buffer_len()`, база `base` pub.
- 15 юнит-тестов в `lib.rs` (не гонялись по заданию PASS 1 — центральный cargo test оркестратора): ctor, загрузка/перечит/NONE-vs-empty, кламп showTime, парсинг LF/CRLF/без-конца/quirk/кап, FadeAlpha, Show/KEY_GAME, клавиши, полная прокрутка→fade→конец→Hide, пропуск строк с сохранением последней, final без фона→HostEndGame, scale_h.

## Stub / dedup (зависимости локально, помечены `dedup` в коде)

- `MenuBaseWindow{name, visible}` + show/hide/is_visible — минимум `CMenuBaseWindow` (window-stack и `background` — за интеграцией/трейтом); `vid_init()`/`reload()` — пустые хуки базы (в Credits.cpp своих тел нет, зовутся из `ui_final_credits` как в C).
- `HFont(u32)` — `uiStatic.hDefaultFont`; константы `UI_MED_CHAR_HEIGHT=26`, `UI_COLOR_WHITE=0xFFFFFFFF`, `ETF_FORCECOL/SHADOW`, `QM_CENTER=0`, `KEY_CONSOLE/GAME/MENU=0/1/2`.
- За трейтом `CreditsEngine`: `com_load_file -> Option<Vec<u8>>` (`None` ≡ NULL/`count==0` без буфера; `COM_FreeFile` ≡ drop), `time()` (`gpGlobals->time`, сек), `screen_width/height` (int; в C макрос-float — деление/вычитание в draw идут во float как в оригинале), `cl_is_active`, `key_set_dest`, `game_title`+`host_end_game` (`gMenu.m_gameinfo.title`), `scale_h` (`h*=scaleY`), `draw_background`, `default_font`, `draw_string`. Плюс записывающий `RecordingEngine`/`EngineCall` для тестов.
- Синглтон `uiCredits` объектом не моделируется: экземпляр `CMenuCredits` держит вызывающий (фреймворк меню при интеграции).

## NEEDS (для сведения в общий крейт)

- Реальные `COM_LoadFile/COM_FreeFile`, `KEY_SetDest`, `HostEndGame`, `CL_IsActive`, `UI_ScaleCoords`, `UI_DrawString`, `background.Draw()`, `gpGlobals->time/scrWidth/scrHeight`, `gMenu.m_gameinfo.title`, `uiStatic.hDefaultFont/scaleY` — заменить dedup-трейт на движковые; `MenuBaseWindow` → настоящий `CMenuBaseWindow` (наследование/композиция с window-stack, `IsVisible`).
- Строки титров сейчас `String` (UTF-8 lossy, обрезка по первому `\0` как C-строка): если движок ждёт сырые байты/цветовые коды строк `credits.txt` — при интеграции перейти на байты в `draw_string`; `strlen` в `_init` тогда считать по байтам исходной строки.
- Глобальный инстанс `uiCredits` + регистрация окна `"Credits"` в стеке меню — на стороне фреймворка.
