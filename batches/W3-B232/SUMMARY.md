# W3-B232 — vgui_font.cpp → Rust (crate `w3_b232`)

Порт `xash3d/vgui_support/vgui_font.cpp` (185 строк) + объявление
`FontCache` из `vgui_main.h:56-115`. Standalone-крейт в `batches/W3-B232/`:
package `w3_b232`, edition 2021, **zero deps**, `src/lib.rs`, без `unsafe`
(`#![forbid(unsafe_code)]`).

## Что делает оригинал

Кэш глифов VGUI: каждый глиф рендерится один раз в текстуру-страницу
256x256 (текущая страница — по одному бакету высоты 16/32/64/128),
заливается в GPU, дальше по запросу отдаются `textureID` + 4 texcoords
из упорядоченного кэша, ключ — `(Font*, ch)`.

## API done (все 4 функции файла — реальные, без заглушек)

- `FontCache::new()` — конструктор: RB-tree кэш с LRU-head sentinel
  (`{0,0}`-запись, `next=prev=self`), `m_pCurrPage = [-1;4]`, пустой
  список страниц. `S_P_FONT_PAGE_SIZE = [16,32,64,128]`,
  `FONT_PAGE_SIZE_COUNT=4`, константы бакетов `FONT_PAGE_SIZE_16/32/64/128`.
- `FontCache::cache_entry_less_func(lhs, rhs)` — сравнение: сначала
  идентичность шрифта, потом знаковый `ch`.
- `FontCache::compute_page_type(char_tall)` — первый бакет со строгим
  `char_tall < size` (высота ровно 16/32/64/128 падает в следующий бакет,
  128+ → `-1`).
- `FontCache::allocate_page_for_char(...)` — дословный поток: переиспользование
  текущей страницы бакета, перенос на новую строку (`nextX=0`,
  `nextY += fontHeight+1`) при `nextX+charWide > wide`, новая страница
  256x256 при `nextY+fontHeight+1 > tall` (квирк: проверка после переноса,
  мутация старой страницы при этом сохраняется), в конце
  `nextX = nNextX + 1`; новая страница: `GenerateTexture` +
  `CreateTexture(id,256,256)`, `fontHeight` = размер бакета.
- `FontCache::get_texture_for_char(font, ch, api, texture_id, tex_coords)` —
  hit: сохранённые `textureID`/`texCoords`; miss: `fontWide` из
  `getCharABCwide` (поле b), аллокация страницы, буфер `128*128*4` RGBA,
  `getCharRGBA(ch,0,0,w,h)`, `BindTexture` + `UploadTextureBlock`,
  texcoords `(drawX/twide, drawY/ttall, (drawX+fontWide)/twide,
  (drawY+fontTall)/ttall)` через `f64` как в C++, вставка записи
  (`page` хранится в `u8` и wrap-ится при ≥256 страницах — как в C++).

Типы: `FontCache`, `CacheEntry` (`CacheEntryT`), `Page` (`PageT`),
`CharCache`, `HCacheEntry=u16`, `FontId=usize`. Поля страниц — `i16`
как C++ `short`, id текстур в API — `i32`.

## Engine → локальные трейты / dedup

- `VguiFont` (dedup: VGUI `Font`) — `id()` (стоит вместо `Font*`),
  `get_tall()`, `get_char_abc_wide(ch,a,b,c)`, `get_char_rgba(...)`.
- `FontTextureApi` (dedup: `vguiapi_t`, `engine/vgui_api.h:192-200`) —
  `bind_texture`, `create_texture`, `upload_texture_block`,
  `generate_texture`, `engine_malloc` (дефолтная реализация — `Vec`).
- `CharCache` (dedup: `CUtlRBTree<CacheEntry_t, HCacheEntry>`) — только
  `Insert`/`Find`/`IsValidIndex`/`operator[]` используются в файле;
  линейный скан по эквивалентности `CacheEntryLessFunc` наблюдаемо
  идентичен (вставки — только после miss). `INVALID_INDEX=65535`
  сохранён, проверка `!= 65535 && IsValidIndex` — как в оригинале.

## Адаптации (не литерал, поведение то же)

- `float **texCoords` → caller-owned `&mut [f32;4]`: в C++ указатель
  целится то в статическую `cacheitem`, то в запись кэша (memcpy там
  закомментирован). Function-static `cacheitem` смоделирован полем
  `static_cacheitem` инстанса (в C++ он общий на все инстансы;
  `g_FontCache` — синглтон, так что эквивалентно): на failure-пути
  `texCoords` остаются stale-координатами прошлого miss, на первом
  вызове — нули. Есть отдельный тест на этот квирк.
- RGBA-буфер: C++ `EngineMalloc`-ит и течёт на каждый глиф; Rust —
  owned `Vec<u8>`, дропается после upload. Содержимое и поток вызовов
  идентичны.
- LRU-список инертен и в оригинале: head самослинкован в конструкторе,
  вставляемые записи несут `next/prev=0` (из статики), вытеснения нет.
- Sentinel-hit квирк: запрос `(font=0, ch=0)` в C++ находит LRU-head и
  читает `m_PageList[0]` (UB/assert на пустом списке); в Rust это
  паника индексации. Реальный `Font*` никогда не null — не воспроизводим.
- `Font*` → `FontId` (`VguiFont::id()`); `byte`-алиас не заводился —
  в файле байт-поверхности нет.

## NEEDS (dedup / интеграция)

- `DEDUP`: `VguiFont`/`FontId` → реальный VGUI `Font` (`VGUI_Font.h`);
  идентичность должна быть стабильна на объект шрифта, как сырой указатель.
- `DEDUP`: `FontTextureApi` → function-pointer таблица `vguiapi_t`
  (`vgui_api.h:192-200`: BindTexture/CreateTexture/UploadTextureBlock/
  GenerateTexture/EngineMalloc).
- `DEDUP`: `CharCache` → общий порт `CUtlRBTree`/ordered-map, если
  появится в скелете; семантику сентинела `65535` сохранить.
- Глобалка `g_FontCache` / инициализация шрифтов (`vgui_int.cpp`) —
  не в этом файле.
- Wrap `page: u8` (>255 страниц) и усечение texture id в `i16`
  (>32767) сохранены; если интеграция расширит типы, поведение
  поменяется только за этими порогами.

## Проверка

Локально: `cargo test` — 9/9 (head self-link, less-func, границы
page-type, miss→upload→hit + ключ по шрифту + прогрессия drawX,
line wrap, vertical overflow → новая страница, tall≥128 failure без
вызовов API, stale static texcoords на failure, out-params аллокатора).
`cargo fmt` применён; clippy — только `too_many_arguments` на
`allocate_page_for_char` (зеркалит C++ сигнатуру из 8 параметров).
PASS 2 (центральный прогон) — за оркестратором.
