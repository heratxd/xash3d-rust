# W3-B235 — vgui_support/vgui_main.h → Rust (PASS 1)

Источник: `xash3d/vgui_support/vgui_main.h` (225 строк).
Крейт: `batches/W3-B235/`, package `w3_b235`, edition 2021, **zero deps**,
`src/lib.rs` (17 тестов). На диске был только `Cargo.toml` — lib создавалась с нуля.

Это заголовочный файл: интерфейс `vgui_support` без тел, кроме inline.
Inline-тела перенесены дословно; всё, что живёт в .cpp, — сигнатуры +
безопасные STUB-ы (без `todo!`-паник) с NEEDS-указателем на соседний батч.

## Done (типы и inline-логика заголовка, реально)

- **dedup-база** (помечены в коде): `Qboolean=bool`, `Vec2`, `VpointT`
  (`point`/`coord`), id-типы `FontId`/`PanelId`/`CursorId` вместо
  `Font*`/`Panel*`/`Cursor*` (как `Font*`-identity в B232),
  `VguiMouseAction`/`VguiKeyAction`/`VguiKeyCode` из `vgui_api.h`
  (значения 1:1, `KEY_LAST=103`, `from_i32`/`as_i32`; алиасы исходных
  имён `VGUI_*`), Valve-обёртки `KeyCode`/`MouseCode` (число без
  проверки), `VguiApiT` — минимальный `vguiapi_t`: только
  `get_cursor_pos` и `draw_shutdown`, используемые этим заголовком.
- **`FontCache`** (строки 56–115): поля 1:1 — `char_cache` (Vec вместо
  `CUtlRBTree<CacheEntry_t, HCacheEntry>`, индекс = `HCacheEntry`),
  `page_list`, `curr_page[4]`, `lru_list_head_index`; константы
  `FONT_PAGE_SIZE_16/32/64/128/COUNT` = 0..4 и
  `S_P_FONT_PAGE_SIZE=[16,32,64,128]`; `CacheEntryT`/`PageT` с полями
  как в C (`u16` хэндл, `i8 ch`, `u8 page`, `i16` страница).
  `new()` — конструктор из `vgui_font.cpp:30` (sentinel LRU сам на себя,
  `curr_page=[-1;4]`); `cache_entry_less_func` (`vgui_font.cpp:43`):
  шрифт, затем символ; `compute_page_type` (`vgui_font.cpp:112`):
  первый бакет с `charTall < size`, иначе `-1` (граница проверена тестом).
- **`CEngineSurface`** (117–189): структура — композиция базы
  (`embedded_panel`) и полей `_translateX/Y`, `_surfaceExtents[4]`,
  `_paintStack`, `_hCurrentFont`, `_hCurrentCursor`, `_drawTextPos[2]`,
  `_drawColor[4]`, `_drawTextColor[4]`; `PaintStateT` со всеми полями
  `paintState_t`. `new(embedded_panel, w, h)` — ctor из `vgui_surf.cpp:31`
  (цвета 255, extents `{0,0,w,h}`; размер — параметрами вместо
  `embeddedPanel->getSize`). `Drop` = `~CEngineSurface` →
  `g_api->DrawShutdown()` если слот задан.
- **Трейт `SurfaceBase`** — все виртуалы заголовка дословно по списку.
  Реализовано для `CEngineSurface`: inline-пустышки (`set_title`,
  `create_popup`, `enable_mouse_capture`, `invalidate`, `set_as_top_most`,
  `apply_changes`, `swap_buffers`), inline-возвраты (`is_within`→true,
  `create_plat`/`recreate_context`→false), `has_focus`→true
  (`vgui_surf.cpp:57`), `get_mouse_pos` через глобальный `g_api`
  (`(0,0)` без него — в C UB), `get_embedded_panel`, чистые записи
  `draw_set_color`/`draw_set_text_color`/`draw_set_text_font`/
  `draw_set_text_pos` (тела-строки из `vgui_surf.cpp`), приватный
  `init_vertex` (точка + translate, `vgui_surf.cpp:78`).
- **`CEngineApp`** (191–197): `App`-база с `external_main`, `new()`
  (default true) / `new_with(bool)`, `main(argc, argv)` — пустой stub
  как inline в заголовке; `char* argv[]` → `&[String]`.
- **Свободные функции** (199–216): трейт `VguiMainHost` (ввод —
  `vgui_input.cpp`/B233, клип — `vgui_clip.cpp`/B231) + обёртки с
  именами C: `VGUI_InitCursors`, `VGUI_CursorSelect`,
  `VGUI_ActivateCurrentCursor`, `VGui_GetPanel` (`void*`→`PanelId`),
  `VGui_RunFrame`, `VGui_Paint`, `VGUI_Mouse`, `VGUI_Key`,
  `VGUI_MouseMove`, `EnableScissor`, `SetScissorRect`, `ClipRect`.
- **Глобалы** (52, 218, 221–222): `g_api` / `g_FontCache` / `surface` /
  `root` как `OnceLock<Mutex<Option<…>>>` — `set_g_api`/`g_api`,
  `set_g_font_cache`/`has_g_font_cache`/`with_g_font_cache_mut`,
  `set_surface`/`has_surface`/`with_surface(_mut)`,
  `set_root_panel`/`root_panel`. Без `unsafe`; отравление мьютекса
  лечится `into_inner`.

## Stub / NEEDS (тела в .cpp соседних батчей)

- `FontCache::get_texture_for_char`, `allocate_page_for_char` — STUB
  (`false`, out-параметры не трогают), NEEDS `vgui_font.cpp` (B232; нужен
  живой `Font` + `g_api`).
- `CEngineSurface`: `create_new_texture_id` (`0` без слота
  `GenerateTexture`), `draw_filled_rect`, `draw_outlined_rect`,
  `draw_print_text`, `draw_set_texture_rgba`, `draw_set_texture`,
  `draw_textured_rect`, `push_make_current`, `pop_make_current` — no-op
  STUB-ы, NEEDS `vgui_surf.cpp` (B236; ходят в `g_api`/`ClipRect`).
  Реализованы по телам surf.cpp: `set_fullscreen_mode` → `false`,
  `set_windowed_mode` no-op, `set_cursor` пишет `_hCurrentCursor`
  (вызов `CursorSelect` — NEEDS B236), приватный `setup_paint_state` —
  только translate (вызов глобального `SetScissorRect` — NEEDS B236/B231).
- Полная таблица `vguiapi_t` (28 слотов `vgui_api.h`) — за B234;
  здесь только 2 слота, реально используемые заголовком.

## Отклонения (только безопасные)

- Указатели `Font*/Panel*/Cursor*` → `usize`-id (нет владельца —
  разыменования остаются за `.cpp`-портами).
- `GetMousePos(int&,int&)` → пара `(i32,i32)`; в C без `g_api` — UB,
  здесь `(0,0)`.
- `VGui_GetPanel(): void*` → `Option<PanelId>`.
- `PaintStateT` публичен (в C++ приватный внутри класса) — иначе тип
  поля стека нельзя именовать; поля `CEngineSurface` приватны с геттерами.
- `Assert(x)` (строка 28, пустой макрос) не портирован — no-op в оригинале.

## Проверка

- `cargo test` в `batches/W3-B235`: **17 passed, 0 failed**, без warnings.
- Тесты: значения enum-ов `vgui_api.h`, константы страниц и границы
  `compute_page_type`, ctor кэша (LRU sentinel, `curr_page`), порядок
  `cache_entry_less_func`, STUB-ы кэша (`false`, out не тронуты), дефолты
  поверхности и inline-тела, surf-стабы без паник, `init_vertex`,
  `CEngineApp`, глобалы (root/fontcache/surface/api), `get_mouse_pos` +
  `DrawShutdown` в `Drop`, диспетч всех 12 свободных функций в мок-хост.

> Примечание: при параллельной работе другой агент уже создал
> `src/lib.rs` + этот `SUMMARY.md` в этом каталоге; файлы не затирались,
> а доведены точечными правками (убран `todo!`, докручены surf/font-стабы).
