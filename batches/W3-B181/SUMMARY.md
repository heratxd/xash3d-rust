# W3-B181 — mainui/menus/Controls.cpp (428 строк)

Порт в Rust: `batches/W3-B181/` (package `w3_b181`, edition 2021, ноль
зависимостей, только `src/lib.rs`). PASS 1 — файлы записаны, `cargo test`
не запускался (центральная проверка оркестратора).

## Реализовано (API)

### Константы и dedup-минимумы

- `ART_BANNER = "gfx/shell/head_controls"`, `KB_ACT_PATH` (`gfx/shell/kb_act.lst`),
  `KB_DEF_PATH` (`gfx/shell/kb_def.lst`), `MAX_KEYS = 256`.
- `K_ESCAPE = 27` (keydefs.h, dedup); `PC_CANCEL=14`, `PC_DONE=19`,
  `PC_USE_DEFAULTS=21`, `PC_ADV_CONTROLS=25` (BtnsBMPTable.h, dedup);
  `dlg_x(width)` (BaseMenu.h `DLG_X`, dedup).
- `UiSound {Launch, Buzz, Key, RemoveKey}` + `path()` (media/*.wav как в
  BaseMenu.cpp; для `Launch` в CS16CLIENT путь другой — решает интегратор).
- `Rect`, `UiStaticOffsets`, `TableColumn`, `MenuButtonSpec`,
  `MenuButtonAction {OpenDefaults, AdvControls, Ok, Cancel}` — dedup Фреймворка.

### Треиты движка/UI (dedup)

- `ControlsEngine`: `key_get_binding`/`key_set_binding` (KEY_*),
  `keynum_to_string`, `client_cmd(immediate, cmd)`,
  `com_load_file -> Option<String>` (COM_LoadFile; FreeFile = drop),
  `pic_load`, `play_local_sound`, `con_printf`, `con_dprintf`,
  `localize` (L, по умолчанию тождество). `None` ≡ NULL из C.
- `ControlsUi`: `show_menu`, `hide_menu`, `show_grab_box`, `hide_grab_box`,
  `show_defaults_box`, `save_and_pop_menu`, `open_adv_controls`
  (все no-op по умолчанию; `impl ControlsUi for ()`).

### Логика (REAL, 1:1 с C)

- `com_parse_file(data, pos)` — порт `COM_ParseFile` (common.c): пропуск
  `<= ' '`, `//`-комментарии, quoted с `\"`, одиночные `{ } ( ) ' ,`,
  слово до пробела/разделителя (разделитель не съедается).
- `get_key_bindings(cmd, eng) -> [i32;2]` — первые два бинда из 0..256
  (stricmp), swap если оба найдены, иначе `-1`. `MenuControls::get_key_bindings` — обёртка.
- `unbind_command(cmd, eng)` — `KEY_SetBinding(i,"")` по case-sensitive
  префиксу `strncmp(..., strlen(cmd))`; пустая команда снимает все бинды.
- `MenuKeysModel` — массивы на 256 строк (`name`, `keys_bind`, `first_key`,
  `second_key`, `num_items`); `get_rows/get_columns (=3)/get_cell_text`
  (колонки 0/1/2, прочие `None`)/`is_line_usable`/`is_cell_text_wrapped`
  (колонка игноримется, как в C).
- `MenuKeysModel::update(eng)` — парсинг `kb_act.lst` парами токенов:
  `blank <label>` — разделитель (очищенные bind-ячейки), иначе
  `<command> <label>`: `GetKeyBindings` до чтения label, цвета
  `^6<name>^7`, `^5` для `MOUSE*` / `^3` иначе, `Con_DPrintf` при
  `keys[0]==keys[1]`, `#`-токены через `localize`. Нет файла:
  `num_items=0` + `Con_Printf` (как в C). Обрезка — в размеры буферов C:
  имя/bind 63 символа, клавиши 19.
- `MenuControls` (поля: модель, `current_index`, баннер, rect/колонки
  таблицы, оба диалога, кнопки, флаги shown/grab/defaults):
  - `enter_grab_mode` — пустая строка → buzz; два бинда → unbind всех,
    иначе (один бинд) существующий не трогается (квирк оригинала);
  - `grab_key_up(key) -> bool` — `` ` ``/`~` → buzz+отмена,
    `K_ESCAPE` → отмена без бинда, иначе `bind "<key>" "<cmd>\n"`
    (ClientCmd TRUE); во всех ветках кроме buzz: Update модели, Hide, Launch;
  - `unbind_entry`, `on_activate_entry`/`on_delete_entry` (line игноримется,
    как в C, работает текущий индекс таблицы);
  - `reset_keys_list` — `kb_def.lst` парами `<key> <cmd>`: `\\` → `\`
    (с обрезкой остатка ключа), `UnbindCommand(cmd)`, `bind "<key>" "<cmd>"\n`,
    в конце Update; нет файла — сообщение про `kb_act.lst` (баг оригинала),
    без Update;
  - `confirm_defaults` — положительный ответ msgBox2 → `reset_keys_list`;
  - `cancel` — `exec keyboard\n` + hide; `save_and_pop_menu`; `show`;
  - `init(eng)` — `_Init`: баннер `ART_BANNER`, rect таблицы
    (360, 230, -20, 465), колонки GameUI_Action/KeyButton/Alternate
    (0.50/0.25/0.25), тексты обоих диалогов, 4 кнопки в исходном порядке
    с id и hint'ами как в C (Adv controls — литерал, не L());
  - `vid_init(eng, statics)` — `_VidInit`: grab-rect
    `(DLG_X+192+xOffset, 256+yOffset, 640, 128)` + Update модели;
  - `activate_button(action, eng, ui)` — диспетчер колбэков кнопок.
- `ui_controls_precache(eng)` — `PIC_Load(ART_BANNER)`;
  `ui_controls_menu(ui)` — Show. Глобалка `uiControls` не портировалась:
  экземпляр `MenuControls` держит интегратор (needed для `ADD_MENU`).

### Stub

- `ControlsUi` по умолчанию — no-op заглушки; рендер таблицы, background,
  message box'ы, `ADD_MENU`, `SaveAndPopMenu`, `UI_AdvControls_Menu` —
 снаружи (`ControlsUi` + владелец экземпляра). Методы треита вызываются
 во всех нужных точках, состояние видимости диалога дублируется полями.
- `CS16CLIENT`-вариант звука Launch в `UiSound::path` не заведён (enum
  недвусмыслен, путь отдаёт non-CS16CLIENT ветку).

## NEEDS

1. **dedup при интеграции**: `ControlsEngine`/`ControlsUi` заменить
   каноническими `EngFuncs`/`CMenuFramework`; убрать локальные дубли
   `K_ESCAPE` (keydefs.h), `PC_*` (полный `EDefaultBtns` — BtnsBMPTable.h),
   `UiSound`/пути (BaseMenu.cpp), `dlg_x`/`UiStaticOffsets` (BaseMenu.h),
   `com_parse_file` (common.c; сигнатура — `(data, pos)`, не указатель),
   `stricmp`-семантика локали (здесь ASCII).
2. **Глобальные состояния C**: `uiControls`, `uiStatic`, `keysList`
   (текущий индекс), message box'ы и `ADD_MENU(menu_controls, ...)` —
   ответственность интегратора; `init` расставляет только данные.
3. **Отклонения от C (осознанные)**:
   - выход `line` за `[0,256)` в модели — `None`/`false`, а не UB/OOB;
   - больше 256 строк в `kb_act.lst` — остановка, а не переполнение массивов;
   - токен `COM_ParseFile` не ограничен 1024 (в C — переполнение буфера);
     обрезка делается при записи (63/31/19/4095 — размеры буферов C);
   - неизвестный `KeynumToString` в grab — пустое имя вместо `(null)`/UB;
   - `name` при отсутствующем файле не чистится (повторяет C: memset там
     только bind/key массивов; `keysBind` старой строки виден при прямом
     доступе к полям публичных массивов).
4. **PASS 1**: сборка/тесты — на стороне оркестратора; в крейт встроены
   unit-тесты (fake engine/ui): GetKeyBindings swap+case, UnbindCommand
   префикс/пустая команда, токенизатор, Update модели (blank/цвета/локализация/
   `-1 -1` DPrintf/нет файла/обрезка/EOF-пара), EnterGrabMode квирк одного
   бинда, все ветки GrabKeyUp, UnbindEntry, ResetKeysList (`\\`→`\`),
   Init/VidInit геометрия, Cancel/кнопки/Precache, пути звуков.
