# W3-B017 — gl_rmisc.c

Источник: `xash3d/engine/client/gl_rmisc.c` (486 строк)
Крейт: `w3_b017`, edition 2021, ZERO deps, `src/lib.rs`

## Важно: расхождение с заданием

В задании сказано «sky, fog, misc helpers», но фактический файл — это
**detail-текстуры + tex-фильтры + R_NewMap**: встроенная таблица
`detail_table` (62 записи), `R_DetailTextureForName` (исключения sky/liquids/
special, substring-матч, случайный выбор варианта `dt_metal%i` и т.п.),
генерация `<map>_detail.txt`, парсинг detail-описаний и texfilters-конфига,
`R_ClearStaticEntities`, `R_NewMap` (sky 256x128 детект + сброс texturechain).
Fog в файле нет вообще (`fogParams` — это `rgbdata_t`/imagelib), sky задан
только одной строкой детекта в `R_NewMap` и исключением_detail для sky.
Портировано ровно то, что есть в файле.

## API done (src/lib.rs, всё REAL, кроме отмеченного)

- Типы этого файла: `Dmaterial` + `DETAIL_TABLE` (62 записи, порядок и дубль
  `bath` ('M' до 'T') сохранены), `Dfilter`, `TexFilterRegistry`
  (вместо глобалок `tex_filters[]`/`num_texfilters` — методы `len/find/contains`;
  свободная форма `r_find_tex_filter` сохранена).
- Dedup-минимумы (помечены `dedup`, заменить каноном при дедупликации):
  `MAX_TEXTURES=4096`, `pixfilter_t` константы (`BLUR_FILTER=0..NUM_FILTERS=4`),
  `FILTER_GRAYSCALE`, GL blend (`GL_MODULATE=0x2100`, `GL_DECAL`, `GL_REPLACE`,
  `GL_ADD`, `GL_BLEND`, `GL_ADD_SIGNED`), `TF_FORCE_COLOR=1<<17`,
  `texType_t` (`TEX_DETAIL=10` и соседи), `ImgFilter` (imgfilter_t),
  `TextureMirror` (texture_t: name/width/height/gl_texturenum/dt_texturenum/
  texturechain→bool), `LeafMirror` (efrags→bool), `WorldMirror`,
  `RendererMirror` (skytexturenum + r_viewleaf/r_oldviewleaf→bool), `MsgLevel`.
- Строковые помощники как в crtlib: `q_stricmp`, `q_strnicmp` (n байт, NUL-семантика),
  `q_stristr_contains`, `q_atof`/`q_atoi` (префиксный разбор), `fs_strip_extension`
  (байт-в-байт из filesystem.c, включая крайние случаи).
- Токенизатор `ComParseFile` = `COM_ParseFile` (common.c): whitespace, `//`,
  quoted с `\"`, односимвольные `{ } ) ( ' ,`; `token_or_empty` зеркалит C-вызовы
  без проверки NULL.
- `r_detail_texture_for_name(name, rng)`: все исключения в порядке C (sky,
  `!lava`/`!slime` по name+1, `!cur_*`, `!`-префикс, origin/clip/hint/skip/
  translucent/3dsky/scroll, `@`, null), substring-матч по таблице,
  `va(detail, Com_RandomLong)` → `rng(l_min,l_max)` + замена `%i`.
- `r_create_detail_textures_list`: ленивое открытие файла при первом матче,
  ошибка открытия → error + break; масштабы `pic/tex * gl_detailscale`,
  без картинки 10.0/10.0; формат строки `"%s detail/%s %.2f %.2f\n"`.
- `r_parse_detail_textures`: генерация при `r_detailtextures>=2` и отсутствии
  файла; фиксы склеенных `{` в texname/detailname как в C; пропуск записей
  с `xScale<=0 || yScale<=0`; загрузка через бэкенд с `TF_FORCE_COLOR`,
  `TEX_DETAIL`, установка xscale/yscale; break после первой совпавшей текстуры.
- `r_parse_tex_filters`: формат `texname filter factor bias blend flags`;
  blur/blur2/edge/emboss (неизвестное молча = BLUR_FILTER, как memset в C),
  blend-имена в обоих регистрах (`modulate`/`GL_MODULATE`…),
  factor==0 → warn+ignore, дубликат → warn+ignore, итог
  `"%i texture filters parsed\n"` (всего в регистре). Баг C с перепутанными
  аргументами в warn про blendFunc воспроизведён буквально и отмечен тестом.
- `r_clear_static_entities`: dedicated → no-op; листья `1..=numleafs`,
  `numStatics=0`, `CL_ClearEfrags`.
- `r_new_map`: `R_ClearDecals` → (если cvar) `"<map>_detail.txt"` →
  очистка efrags → `skytexturenum=-1`, viewleaf-и NULL → детект sky
  (`starts_with("sky")` чувствительно к регистру, 256x128) + сброс
  texturechain у всех → `R_SetupSky`/`GL_BuildLightmaps`/`R_GenerateVBO`.
- Тесты (13): таблица/дубль bath, все исключения, порядок матчей и RNG-диапазоны,
  масштабы+ленивое открытие, no-open/open-fail, парсинг detail (+плохие
  масштабы, `{`-texname, генерация на level 2), texfilters полный цикл
  (+баг blendFunc, missing file), clear-statics (dedicated/normal), new_map
  (sky-детект с регистром и размером, порядок вызовов, detail off),
  токенизатор/числа, strip-extension.

## STUB (todo!() за трейтом RmiscServices)

Все внешние зависимости — дефолты трейта `todo!()`, список:
`is_dedicated` (Host_IsDedicated), `fs_file_exists`, `fs_load_file`,
`fs_open_write`/`fs_write`/`fs_close`, `fs_load_image_size` (FS_LoadImage),
`gl_load_texture`, `gl_set_texture_type`, `gl_set_texture_scales`,
`clear_efrags`, `clear_decals`, `setup_sky`, `build_lightmaps`,
`generate_vbo`. `TodoRmiscBackend` их не переопределяет — любой реальный
вызов = panic с именем зависимости. `msg_dev` по умолчанию no-op
(парсеры дополнительно возвращают строки в outcome-структурах).

Сознательные безопасные отклонения (в C — UB/краш): NULL-текстуры в списках
пропускаются; `numleafs` клампится к длине `leaves`; регистр фильтров при
`MAX_TEXTURES` записи пропускает с предупреждением вместо записи за массив;
успешность `fs_write` учитывается в счётчике (C игнорирует результат);

## NEEDS (от оркестратора/центральной интеграции)

- Реализация `RmiscServices` поверх реального FS/GL/хоста движка
  (FS_Open/LoadFile/LoadImage, GL_LoadTexture/SetTextureType, R_GetTexture,
  CL_ClearEfrags, R_ClearDecals, R_SetupSky, GL_BuildLightmaps, R_GenerateVBO,
  Host_IsDedicated, MsgDev).
- Канонические типы при дедупликации: `imgfilter_t`, `texture_t`, `mleaf_t`,
  `worldmodel_t`, `refdef/movevars.skyName`, `tr` (gl_refdef), `clgame.numStatics`,
  cvars `r_detailtextures`/`gl_detailscale`, `Com_RandomLong` (здесь rng-замыкание).
- Центральный `cargo test` (PASS 1: тесты не запускались автором).

## FIX PASS (W3-B017, E0106)

- Лог `BATCH_TEST_REPORT2.md`: `error[E0106]: missing lifetime specifier` на
  `r_find_tex_filter` (`src/lib.rs:348`).
- Фикс (1 строка, семантика сохранена): возвращаемый `&ImgFilter` — это
  `&tf.filter` из реестра (как в методе `TexFilterRegistry::find`, где
  элайжн привязывает выход к `&self`), поэтому lifetime привязан только к
  `registry`:
  `pub fn r_find_tex_filter<'a>(registry: &'a TexFilterRegistry, texname: &str) -> Option<&'a ImgFilter>`
  Подсказка компилятора с общим `'a` для обоих аргументов не использована —
  она была бы строже необходимого.
- Проверка: `cargo test` — GREEN, 13 passed / 0 failed / 0 ignored
  (doc-tests: 0).

## REALIZATION (W3-B017)

Только `src/lib.rs` (+ этот SUMMARY); API и все 13 прежних тестов сохранены
без изменений. Собственная логика файла (sky-детект 256x128 в `r_new_map`,
detail-таблица/исключения, парсеры, токенизатор) была настоящей и не тронута
(единственная правка в ней: `handle.expect(...)` → `let Some(h)…else break`
в `r_create_detail_textures_list` — panic-путь убран).

Было → стало:

- `grep -c 'todo!()' src/lib.rs`: **3 → 0** (3 строки — упоминания в
  док-комментах; кодовых `todo!("…")` в дефолтах трейта было **15 → 0**).
  `panic!`/`unimplemented!`: 0 → 0.
- Дефолты `RmiscServices`: все `todo!()` → нейтральные тела (bool → `false`,
  Option → `None`, texnum → `0`, void → no-op) — пустой impl валиден («нет
  движка»), собственная логика работает поверх него без паник (тест
  `trait_defaults_are_neutral_and_owned_logic_runs` гоняет sky-детект и
  clear-statics на нейтральном бэкенде).
- `TodoRmiscBackend` сохранён как API (теперь честный нейтральный no-op) +
  алиас `NeutralRmiscBackend`.

Добавлен `RealRmiscBackend` (стиль W3-B003: `#[link(name = "GL")] extern "C"`,
внешних крейтов нет, `Cargo.toml` не тронут):

| Метод trait'а | Дефолт | `RealRmiscBackend` |
|---|---|---|
| `is_dedicated` | `false` | поле `dedicated` (`with_dedicated`) |
| `fs_file_exists` | `false` | `Path::is_file` под корнем |
| `fs_load_file` | `None` | `std::fs::read` + lossy UTF-8 |
| `fs_open_write` | `None` | create/truncate + `create_dir_all` родителя, реестр handle'ов |
| `fs_write` | `false` | `write_all`+`flush`; чужой handle → `false` |
| `fs_close` | no-op | remove из реестра (drop закрывает) |
| `fs_load_image_size` | `None` | [`parse_image_size`]: PNG-IHDR / GIF / BMP / TGA / JPEG-SOF по реальным байтам |
| `gl_load_texture` | `0` | [`decode_tga`] (raw/RLE, 24/32bpp + 8bpp gray → RGBA) → `glGenTextures`/`glBindTexture`/`glTexParameteri`/`glTexImage2D`, `glGetError`≠0 → delete+0; промах/не-TGA → 0 до всякого GL |
| `gl_set_texture_type` | no-op | реестр (`gltexture_t.type` в C — поле, не GL-вызов) |
| `gl_set_texture_scales` | no-op | реестр (`xscale`/`yscale`) |
| `msg_dev` | no-op (как было) | `eprint!` в stderr |
| `clear_efrags`/`clear_decals`/`setup_sky`/`build_lightmaps`/`generate_vbo` | no-op | **не переопределены** — функции рендерера движка (`gl_rmain.c`/`gl_sky.c`/`gl_decals.c`/`gl_rsurf.c`), в libGL их нет: NEEDS интегратора |

Контекст GL крейт не создаёт (интегратор: glX/EGL/SDL) — как W3-B003;
`gl_load_texture` безопасно возвращать 0 без контекста (GL-вызов только
после успешного декода). PNG/JPEG-декод пикселей для загрузки — imagelib
движка, пока только TGA (деталь-текстуры `gfx/detail` — TGA); размеры
картинок при этом читаются для всех пяти форматов выше.

Проверка: `CARGO_TARGET_DIR=/tmp/opencode/real-w3b017 cargo test` —
**16 passed; 0 failed; 0 ignored; 0 warnings** (13 прежних + 3 новых:
`trait_defaults_are_neutral_and_owned_logic_runs`,
`real_backend_fs_roundtrip_and_registry` — запись/чтение файла, PNG-размер,
реестр, пропуск GL без файла; `image_size_headers_and_tga_decoder` —
PNG/GIF/BMP/JPEG/TGA-заголовки, raw+RLE TGA с флипом/swizzle).
Логи: `before.log` (13 passed) / `after1.log` в том же каталоге.
Бинарь тестов линкуется с libGL (`ldd` → libGL.so.1; `nm -D`:
glBindTexture/glGenTextures/glGetError/glTexImage2D) — GL-вызовы в тестах
не исполняются (нет контекста), проверяются декодер/заголовки/FS/реестр.
