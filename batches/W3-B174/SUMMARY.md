# W3-B174 — mainui/font/StbFont.cpp (422) + StbFont.h (65)

stb_truetype-бэкенд шрифта (`#if MAINUI_USE_CUSTOM_FONT_RENDER && MAINUI_USE_STB`):
поиск файла шрифта по платформам (Android `/system/fonts`, Linux fontconfig,
Apple `/Library/Fonts`, Win32 `%WINDIR%\Fonts`), загрузка байт TTF, метрики
`stbtt_*`, ABC-кэш (`CUtlRBTree<abc_t,int>`), блит глифа в RGBA с клиппингом
и пост-эффекты базы (blur/outline/scanline/strikeout).

Порт: `src/lib.rs`, zero deps, edition 2021. Логика глифов — вся настоящая;
за трейтами только вызовы `stbtt_*` и платформенный I/O локатора.

## API готово (реально, `src/lib.rs`)

- [`CStbFont`] (поля 1-в-1: `abc_cache`, `real_font_file[4096]` → `String`,
  `font_data`, `font_info`, `scale` + dedup-поля базы) и `new`/`default`
  (деструктор C `delete[] m_pFontData` — drop `Vec`, отдельного кода нет).
- `find_font_data_file(name, platform, weight, flags, locator, log)` — все
  четыре ветки C настоящие, включая фолбэки и Linux-рекурсию с пустым именем
  при `strlen < 2`: Android (Roboto/RobotoCondensed: BoldItalic/Bold/
  LightItalic/Light/Italic/Regular по weight>500/<400 и italic; иначе
  DroidSans[+Bold]; фолбэк на DroidSans, `None` для самого DroidSans),
  Apple (Trebuchet MS: Bold Italic/Bold/Italic; иначе Tahoma[+Bold]; фолбэк
  на Tahoma), Win32 (Arial → `arial.ttf`, иначе `trebucbd.ttf`, всегда успех),
  Linux (команда `fc-match -f %{file} "<name>"[:style=Italic][:weight=N]`
  обрезается до 255 символов, как буфер `cmd[256]` в C). Параметр `tall`
  в оригинале не используется нигде — в сигнатуре опущен (осознанно).
- `create(...)` — порядок присвоений полей и очистки имени точь-в-точь как C:
  параметры пишутся всегда; имя сбрасывается при провале поиска и при провале
  init, но **не** при ошибках open/read; HACK `scale = ScaleForPixelHeight(tall+2)`;
  `ascent = (int)(raw * scale)`; `height`/`maxCharWidth` из bounding box
  (комментарий C «maybe wrong!» сохранён). Точные строки логов — константы
  в коде (`Unable to find/open/read/create...`, `fontconfig: ...`).
- `get_char_abc_widths(ch) -> (a,b,c)` — кэш по `ch` (`BTreeMap`, порядок
  поиска как RBTree); формула: `a=bearing*scale`, `b=width*scale`,
  `c=(advance-bearing-width)*scale`, затем `-=blur+outline` от `a`,
  `+=blur+outline` и `+1` (margin без хинтинга) к `b`, outline-поджим
  отрицательных `a`/`c` (`+= outlineSize`) при `outlineSize != 0`.
- `get_char_rgba(ch, pt, sz, rgba) -> Size` — прогрев ABC-кэша, клиппинг
  (`pushDown = ascent + bm_top`, `pushLeft = bm_left`, `xstart/ystart/xend/yend`
  обрезаются по `sz` формулами C), блит `PackRGBA(255,255,255,alpha)` LE-байтами
  по u32-смещениям C (ноль-пиксели пишутся нулём), `drawSize = extent +
  2*blur + 2*outline`, затем `apply_blur/outline/scanline/strikeout` в порядке C.
  Индекс битмапа — `j*bm_width + i` (буфер в C сдвинут на `ystart*bm_width`).
- `has_char` — всегда `true`, как в C (codepoint не проверяется).
- Dedup-база (`CBaseFont`, поля/геттеры/эффекты из BaseFontBackend.h/.cpp):
  `get_name/tall/weight/flags/ascent/max_char_width/efx_offset/height`
  (`height + blur + outline`), `get/set_ellipsis_wide`, `is_equal_to`
  (stricmp-семантика ASCII), `get_texture_name(len)` (манглинг
  `i/u/g{blur}{brighten:.2}/o{}/s{}{:.2}`), `apply_blur` (гаусс: литералы
  `3.14`/`2.7`, эксклюзивные верхние границы цикла как в C),
  `apply_outline` (**квирк C сохранён**: цикл `y` от `pt.x`, `x` от `pt.y`),
  `apply_scanline` (строки `y % offset == 0` пропускаются, альфа не трогается),
  `apply_strikeout` (строка `h*0.5`, rgb=127/a=255). Все помечены `dedup:`.

## API — стабы (`todo!()`, нужен адаптер интегратора)

- Трейт [`StbTrueType`] — 8 методов, дефолты `todo!()`, [`StbTrueTypeStub`]
  готовый стаб: `init_font`, `scale_for_pixel_height`, `get_font_v_metrics`,
  `get_font_bounding_box`, `find_glyph_index`, `get_glyph_box`,
  `get_codepoint_h_metrics`, `get_codepoint_bitmap`. Возвраты — значения
  вместо out-указателей C (`GlyphBitmap` владеет `Vec<u8>`; в C буфер
  `stbtt_GetCodepointBitmap` никем не освобождается).
- Трейт [`FontLocator`] — 4 метода, дефолты `todo!()`, [`FontLocatorStub`]:
  `file_readable` (`access(R_OK)`), `fontconfig_match` (`popen`+`fgets`+
  `pclose`; `None` — pipe/статус), `windir` (`getenv("WINDIR")`),
  `read_font_file` (`fopen`/`fread` целиком; `FontReadError::Open/Short` —
  две разные C-строки лога).
- Трейт [`FontLog`] (`Con_DPrintf`): дефолт — no-op, не стаб-паника;
  [`NoopFontLog`] и `impl FontLog for ()` — готовые заглушки.
- [`StbttFontInfo`] — минимальная локальная заглушка `stbtt_fontinfo`
  (dedup): только поля, видимые этому коду; реальной раскладки stb нет.

## Типы (dedup)

- `Point`/`Size` — Coord.h; `byte` — common.h; `pack_rgba` — Utils.h;
  `FONT_ITALIC/UNDERLINE/STRIKEOUT` — FontRenderer.h; `AbcT` — StbFont.h
  (`Ord` только по `ch`, как `operator<`); поля базы — BaseFontBackend.h.
  Все помечены `dedup:` в коде, при склейке заменить общими.
- `m_szName[32]` → `String` обрезанная до 31 символа (`Q_strncpy`-семантика,
  режет по символам; для ASCII-имён совпадает с байтовым `snprintf`).

## Отличия от C (осознанные)

- Указатели → значения: out-параметры стали возвратами (`drawSize`,
  `(a,b,c)`, кортежи метрик); `m_pFontData` — `Option<Vec<u8>>` ровно длины
  файла (в C `len+1` с неинициализированным хвостом); при повторном `create`
  старый буфер освобождается (в C — утечка присвоением без `delete[]`).
- Нет созданного шрифта / `init_font` вернул `None` в блите: пустой битмап
  и `(0,0,0)` из ABC без записи в кэш (в C — разыменование нулевого/
  частичного `m_fontInfo`, UB). Эффекты при этом всё равно применяются.
- Записи в `rgba` и чтение битмапа — с проверкой границ среза (в C —
  указательная арифметика без проверок, выход за буфер = UB); арифметика
  клиппинга — `wrapping_*` там, где в C знаковый переполнение было бы UB.
- Linux: две C-ошибки fontconfig («Error opening pipe» / «Command not
  found...») схлопнуты трейтом в один `None` → только первая строка лога.
  Trailing '\n' ответа адаптер должен отрезать сам (в C `fgets` его
  сохраняет; `fc-match -f %{file}` перенос не печатает).
- Win32: `getenv("WINDIR") == NULL` в C — UB в `snprintf`; адаптеру
  рекомендуется пустая строка (путь получится `\Fonts\...`).
- `apply_blur` при `blur < 0` — безопасный выход (в C `new float[negative]` — UB);
  `apply_*` публичны (в C — protected базы), чтобы интегратор мог звать их
  для других бэкендов после dedup базы.

## NEEDS

- **Адаптер `stb_truetype`** (FFI на `stb_truetype.h`, ZERO-deps крейт его не
  тянет): реализовать 8 методов трейта; расширить [`StbttFontInfo`] до
  реальной раскладки и решить владение данными — `stbtt_fontinfo` хранит
  указатель на байты TTF, а [`CStbFont`] держит их в `font_data` (адрес
  `Vec` стабилен до следующего `create`, но после `create`-фейла/`drop`
  указатель висячий — адаптеру копировать байты в info или пересоздавать).
- **Адаптер `FontLocator`** по платформам: `access(R_OK)` / `popen(fc-match)`
  (отрезать trailing '\n', вернуть `None` при pipe-fail или `pclose != 0` —
  тогда вторая C-строка лога потеряна) / `getenv("WINDIR")` / чтение файла
  с разделением Open vs Short. Платформу подбирать [`current_platform()`].
- **Атлас не в этой паре**: `CBaseFont::UploadGlyphsForRanges` /
  `DrawCharacter` (текстура-атлас 256×256, `glyph_t`-кэш, `m_iEllipsisWide`
  из `'.'`) живут в BaseFontBackend.cpp — при склейке dedup базы с портом
  BaseFontBackend; здесь только поля базы и пост-эффекты. `set_ellipsis_wide`
  оставлен интегратору/атласу.
- Проверка с настоящим TTF и stb_truetype — в PASS 1 не делалась (только
  19 unit-тестов на фейковом трейте: метрики, кэш, клиппинг в обе стороны,
  все 4 платформенные ветки поиска, эффекты, стаб-паники).

## DEDUP wave2E

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`; `xtypes` не правился).

- **Заменено (2)**: `Point { x, y: i32 }`, `Size { w, h: i32 }` (Coord.h) — локальные определения и `impl new` удалены, `pub use xtypes::{Point, Size};` (публичные имена сохранены). Канонический `new` тождествен по сигнатуре (const fn — суперсет). Доступы к полям, литералы `Size { … }` и вызовы канонных методов в файле отсутствуют/не меняются.
- **Rect**: в файле отсутствует — мигрировать нечего. **KEPT локально: ничего** (beyond-canon impls/полей у Point/Size нет).
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup2e-W3-B174 cargo test`): `test result: ok. 19 passed; 0 failed; 0 ignored` (+ doctests `0 passed`). Baseline до миграции — тот же счётчик 19.

## REALIZATION (W3-B174)

Было: 19 тестов, трейты [`StbTrueType`]/[`FontLocator`] — только `todo!()`-дефолты
и стабы `StbTrueTypeStub`/`FontLocatorStub`; нужен был адаптер интегратора
(см. NEEDS выше — пункты про `stb_truetype` и `FontLocator` закрыты ниже,
стабы оставлены как явные фейки и по-прежнему паникуют, тест `stubs_panic_todo`
сохранён; сигнатуры трейтов и `CStbFont` не менялись).

### `RealStbTrueType` — адаптер на `w3_b173`

В `Cargo.toml` добавлена path-зависимость `w3_b173 = { path = "../W3-B173" }`
(крейт W3-B173 не правился). Проверено по публичному API B173: все 8 нужных
методов есть с совпадающими формами — `FontInfo::new/init_font`,
`scale_for_pixel_height`, `font_v_metrics`, `font_bounding_box`, `find_glyph_index`,
`glyph_box`, `codepoint_h_metrics`, `codepoint_bitmap`. Два расхождения форм,
закрытые адаптером:

- **Владение байтами**: `w3_b173::FontInfo<'a>` заимствует слайс, а методы
  трейта получают только `&StbttFontInfo`. Решение без unsafe и без утечек:
  в `StbttFontInfo` добавлено поле `pub font_data: Arc<Vec<u8>>` (копия байт
  при `init_font`; `Arc` — клоны info дешёвые), адаптер пересобирает
  `FontInfo` из него на каждый вызов. Цена — повторный разбор таблиц TTF
  на глиф; альтернатива (leaked `'static`) сознательно не выбрана. Плюс:
  `init_font` заполняет `num_glyphs`/`ascent`/`descent`/`line_gap` из
  распарсенного шрифта. `Debug` у `StbttFontInfo` теперь не печатает байты
  (только `font_data_len`). Это единственное изменение публичной формы:
  исчерпывающий литерал `StbttFontInfo { … }` снаружи теперь требует
  `..Default::default()` или новое поле.
- **`scale`**: у B173 параметр `f32`, у трейта C-шный `i32` — конверсия
  `height as f32` внутри адаптера.
- Пустой глиф: B173 `glyph_box → None` маппится в `(0,0,0,0)` (в C при этом
  out-параметры не писались — UB, как уже отмечено в «Отличия от C»).
  Неинициализированный/фейковый `info` (пустой `font_data`) не паникует:
  v-метрики из кэшированных полей, остальное нули/`None`, `scale = 0.0`.
- Битмап: `w3_b173::GlyphBitmap { pixels, width, height, xoff, yoff }` →
  локальный `{ data, width, rows: height, left: xoff, top: yoff }`.

### `RealFontLocator` — std-only реализация `FontLocator`

- `file_readable`: `fs::metadata(path).is_file()` + успешный
  `File::open(path)` — приближение `access(R_OK)` (каталог/отсутствующий/
  нечитаемый по правам путь → `false`).
- `windir`: `env::var_os("WINDIR")`, нет переменной → пустая строка
  (рекомендация SUMMARY соблюдена; в C был UB).
- `read_font_file`: `File::open` (ошибка → `Open`), чтение целиком,
  длина по metadata сверяется с прочитанной (несоответствие/ошибка чтения
  → `Short`) — зеркалит C `fseek/ftell/fread != len`.
- `fontconfig_match`: сначала настоящая команда через `sh -c` (как `popen`
  в C; первая строка stdout обрезается от `\n`, статус ≠ 0/spawn-fail →
  переход к фолбэку). Фолбэк — скан `font_dirs`: рекурсивно (≤8, сортировка
  по пути, детерминированно) собираются `.ttf/.otf/.ttc`, имя из кавычек
  команды нормализуется (lowercase, только alphanumeric) и матчится по
  имени файла; `:style=Italic`/`:weight=>500` дают бонусы italic/bold
  вариантам и штрафы лишним. Пустое/неизвестное имя → лучший дефолтный
  файл (как `fc-match ""`), `None` только если файлов нет вовсе.
  Отклонение от C осознанное: при недоступном `fc-match` вместо лога
  «Error opening pipe!» поиск продолжается сканом.
- `common_font_dirs()`: `$XDG_DATA_HOME/fonts`, `$XDG_DATA_DIRS/*/fonts`,
  `~/.fonts`, `~/.local/share/fonts`, `/usr/share/fonts`,
  `/usr/local/share/fonts`, `/system/fonts`, `/Library/Fonts`,
  `/Library/Fonts/Supplemental`. Поля `font_dirs`/`use_fontconfig`
  публичны — тесты и интегратор могут сузить скан и отключить `fc-match`.

### Проверка

`CARGO_TARGET_DIR=/tmp/opencode/real-w3b174b cargo test` → **27 passed**
(19 прежних + 8 новых): реальный системный TTF через адаптер (init, метрики,
glyph index/box, h-метрики, битмап байт-в-байт по размеру/содержимому),
e2e `create → ABC → GetCharRGBA` на настоящем шрифте (скан-фолбэк локатора
с копией TTF во временный каталог), мусорный ввод → `init_font None`,
пустой info без паники, locator readable/read/Open/Short (+ нечитаемый файл
`000` → `file_readable == false`; пустой вывод `fc-match` уходит в скан-фолбэк),
`WINDIR` из env,
фолбэк-скан (regular/bold-italic/italic/дефолт для пустого и неизвестного
имён, Linux-`FindFontDataFile` без `fc-match`), живая `fc-match` команда
через `sh -c` возвращает читаемый файл шрифта. Условные тесты на системных
шрифтах пропускаются, если шрифтов нет (паттерн B173). Предупреждение
`byte` (non_camel_case) — прежнее, не наше.

## REALIZATION CLEANUP (W3-B174)

Было: дефолты [`StbTrueType`] (8 методов) и [`FontLocator`] (4 метода) —
паникующие стабы (12 вызовов todo-макроса + 5 упоминаний в комментариях,
`grep -F` по буквальной пустой форме давал 5); стабы
`StbTrueTypeStub`/`FontLocatorStub` падали на любом вызове, тест
`stubs_panic_todo` проверял паники. Реальные `RealStbTrueType`/
`RealFontLocator` не трогались.

Стало: все дефолты трейтов — нейтральные возвраты по сигнатурам, без паник:
`init_font`/`get_codepoint_bitmap`/`fontconfig_match` → `None`,
`scale_for_pixel_height` → `0.0`, `find_glyph_index` → `0`, метрики →
`(0,0,0)`/`(0,0,0,0)`/`(0,0)`, `file_readable` → `false`, `windir` →
пустая строка, `read_font_file` → `Err(FontReadError::Open)` (нейтральная
ошибка открытия вместо выдуманных пустых данных). Стабы остались пустыми
`impl` на дефолтах. Тест переименован в `stubs_are_neutral` и проверяет
нейтральные значения всех 12 методов обоих стабов. Док-комментарии у
трейтов/стабов переписаны под нейтральные дефолты.

Проверка: `grep` по `src/lib.rs` — 0 вхождений; `CARGO_TARGET_DIR=/tmp/opencode/real-w3b174c cargo test` → **27 passed; 0 failed** (тот же счётчик, предупреждение `byte` прежнее).
