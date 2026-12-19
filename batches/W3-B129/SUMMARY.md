# W3-B129 — mainui/Btns.cpp

Оригинал: `xash3d/mainui/Btns.cpp` (153 строки) — одна функция `UI_LoadBmpButtons`:
режет атлас `gfx/shell/btns_main.bmp` (высота кратна 78 = 26×3 состояния) на
отдельные BMP-картинки кнопок и заливает каждую через `PIC_Load` под именами
`#btns_0.bmp`, `#btns_1.bmp`, …, хэндлы — в `uiStatic.buttonsPics[]`.

## API / что сделано (всё REAL, заглушек нет)

`src/lib.rs`:

- Константы: `ART_BUTTONS_MAIN` (стр. 28), `BUTTONS_HEIGHT=78` (108),
  размеры packed-структур 14/40/4 (35–64), `PC_BUTTONCOUNT=71` — dedup
  из `BtnsBMPTable.h:92`.
- `BitmapFileHeader` (14 байт), `BitmapInfoHeader` (40 байт), `RgbQuad` (4 байта):
  `parse`/`to_bytes`, little-endian, roundtrip-тест.
- `pic_count_for_height` (111), `padded_stride` (114) — формулы как в C.
- `plan_split(&[u8]) -> Result<SplitPlan, BtnsError>` (83–121): палитра
  (96–105), stride/cutted/cutted_bmp_size (113–115), новые заголовки
  `bfSize`/`bfOffBits`/`biHeight=78`/`biSizeImage` (118–121). Квирк сохранён:
  фикс `biClrUsed=256` для 8bpp делается **до** копирования в `NewInfoHdr`
  (89–93), а для <8bpp — **после** (99–101), поэтому у 4bpp в нарезке
  `biClrUsed` остаётся 0 при `palette_sz=(1<<bitcount)*4`.
- `split_bmp_buttons(&[u8]) -> Result<Vec<Vec<u8>>, BtnsError>` (116,126–149):
  порядок bottom-up — картинка 0 = последний срез файла, далее назад по
  `cutted_img_sz`; в буфер: filehdr + infohdr + палитра (если ≤8bpp) + пиксели.
  Квирк стр. 134: длина infohdr в нарезке = `biSize`; при `biSize != 40`
  в C это чтение за пределы структуры/неинициализированный хвост — здесь
  усечение/zero-pad до `biSize` (при нормальном 40 без разницы).
- Трейт `BtnsEngine` (dedup): `com_load_file` (`COM_LoadFile`, 75),
  `pic_load -> Himage` (`PIC_Load`, 146), `con_printf` (`Con_Printf`, 79).
  `COM_FreeFile`/`MALLOC`/`FREE` схлопнулись в owned `Vec<u8>` (дроп = free, 151–152).
- `ButtonsStatic { buttons_pics: [Himage; 71], buttons_width, buttons_height }` —
  dedup-срез `uiStatic_t` (`BaseMenu.h:111-114`); `Himage = i32` — dedup
  (`engine/menu_int.h:23`).
- `ui_load_bmp_buttons(engine, ui)` (70–153): memset только `buttonsPics` (72);
  нет файла/пустой буфер → точная строка not found (79) и return с
  нетронутыми width/height; иначе width=`biWidth`, height=78 (107–108),
  аплоад `#btns_<i>.bmp` по порядку (128,146).

## Отклонения (безопасность, в C было UB)

- Короткий буфер, обрезанные палитра/пиксели, `biWidth<=0`, `biHeight<0`,
  `biBitCount==0` → `BtnsError`, не UB. В загрузчике: план не распарсился —
  сообщение `invalid btns_main.bmp` и return после memset; пиксели
  обрезаны — width/height уже выставлены (как в C), затем bail-out.
- `pic_count > PC_BUTTONCOUNT`: в C запись за границу `buttonsPics[]`;
  здесь аплоадится/хранится только первые 71 (`take(PC_BUTTONCOUNT)`),
  сам `split_bmp_buttons` возвращает все срезы.
- `biHeight < 78` → 0 картинок (цикл C не выполняется), не ошибка.

## Тесты (12, в `src/lib.rs::tests`)

Заголовки roundtrip; формулы; план+нарезка 8bpp/2 картинки (порядок срезов,
палитра, хедеры); 24bpp без палитры; квирк 4bpp; высота <78; ошибки
checked-арифметики/обрезок; загрузчик: успех, not-found (очистка только
пиков), обрезанные пиксели, кап 71 при 72 картинках. Синтетические BMP
собираются в тестах, моки движка — локальные.

## NEEDS

- Интегратор: реализовать `BtnsEngine` поверх реальных
  `EngFuncs::COM_LoadFile/PIC_Load/Con_Printf` и привязать `ButtonsStatic`
  к глобальному `uiStatic` (dedup-типы `Himage`, `PC_BUTTONCOUNT` заменить
  общими при склейке с `BtnsBMPTable.h`/`menu_int.h`).
- Больше ничего: файл самодостаточен, зависимостей вне трейта нет.

## MAINUI MENU (2026-12-19, аудит)

Аудит против `Btns.cpp`: REAL всё — `UI_LoadBmpButtons` режет атлас
`gfx/shell/btns_main.bmp` (высота кратна 78) на `#btns_N.bmp` через
`BtnsEngine` трейт. Заглушек нет.
Интегратор: `BtnsEngine` поверх `EngFuncs::COM_LoadFile/PIC_Load/Con_Printf`
(W3-B135), `ButtonsStatic` привязать к `uiStatic.buttons_pics` (W3-B127);
пикчи кнопок нужны `CMenuPicButton` (B158 — не этот scope, фасад B127
рисует через `UiBackend::pic_draw` до неё).
Тесты: `12 passed; 0 failed; 0 ignored` (baseline).

