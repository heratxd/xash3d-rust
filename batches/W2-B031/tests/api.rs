//! Тесты порта keys.c: таблица имён, stringification, bind/unbind,
//! разбор +cmd/-cmd, диспетчер Key_Event.

use w2_b031::*;
use std::os::raw::c_int;

#[derive(Default)]
struct Fake {
    // концентрируемые действия
    cbuf: Vec<String>,
    cbuf_exec: usize,
    cbuf_insert: Vec<String>,
    msgs: Vec<String>,
    dev_msgs: Vec<String>,
    host_errors: Vec<String>,
    toggles: usize,
    registered: Vec<(String, String)>,
    console_keys: Vec<c_int>,
    message_keys: Vec<c_int>,
    ui_keys: Vec<(c_int, bool)>,
    ui_chars: Vec<c_int>,
    con_chars: Vec<c_int>,
    vgui: Vec<(c_int, c_int)>,
    touch: Vec<(c_int, bool)>,
    client_events: Vec<(bool, c_int, Option<String>)>,
    client_ret: bool,
    text_inputs: Vec<(bool, bool)>,
    mouse_toggles: Vec<(c_int, keydest_t)>,
    menus: Vec<bool>,
    paused_sets: Vec<bool>,
    clear_states: usize,
    // опросы состояния
    state: Option<connstate_t>,
    mouse: bool,
    con_vis: bool,
    background: bool,
    use_text_api: bool,
    textmode: bool,
    xashds: bool,
    paused: bool,
    has_dll: bool,
}

impl Fake {
    fn new() -> Self {
        Fake { client_ret: true, ..Default::default() }
    }
    fn state(&self) -> connstate_t {
        self.state.unwrap_or(connstate_t::ca_active)
    }
}

impl KeyHooks for Fake {
    fn client_state(&self) -> connstate_t { self.state() }
    fn mouse_visible(&self) -> bool { self.mouse }
    fn con_visible(&self) -> bool { self.con_vis }
    fn is_background(&self) -> bool { self.background }
    fn menu_use_text_api(&self) -> bool { self.use_text_api }
    fn host_textmode(&self) -> bool { self.textmode }
    fn xashds_hacks(&self) -> bool { self.xashds }
    fn refdef_paused(&self) -> bool { self.paused }
    fn has_client_dll(&self) -> bool { self.has_dll }

    fn register_command(&mut self, name: &str, desc: &str) {
        self.registered.push((name.to_string(), desc.to_string()));
    }
    fn cbuf_add_text(&mut self, text: &str) { self.cbuf.push(text.to_string()); }
    fn cbuf_execute(&mut self) { self.cbuf_exec += 1; }
    fn cbuf_insert_text(&mut self, text: &str) { self.cbuf_insert.push(text.to_string()); }
    fn msg(&mut self, text: &str) { self.msgs.push(text.to_string()); }
    fn msg_dev(&mut self, text: &str) { self.dev_msgs.push(text.to_string()); }
    fn toggle_console(&mut self) { self.toggles += 1; }
    fn console_key(&mut self, key: c_int) { self.console_keys.push(key); }
    fn message_key(&mut self, key: c_int) { self.message_keys.push(key); }
    fn ui_key_event(&mut self, key: c_int, down: bool) { self.ui_keys.push((key, down)); }
    fn ui_char_event(&mut self, ch: c_int) { self.ui_chars.push(ch); }
    fn con_char_event(&mut self, ch: c_int) { self.con_chars.push(ch); }
    fn vgui_key_event(&mut self, key: c_int, down: c_int) { self.vgui.push((key, down)); }
    fn touch_key_event(&mut self, key: c_int, down: bool) { self.touch.push((key, down)); }
    fn client_key_event(&mut self, down: bool, key: c_int, binding: Option<&str>) -> bool {
        self.client_events.push((down, key, binding.map(|s| s.to_string())));
        self.client_ret
    }
    fn client_clear_states(&mut self) { self.clear_states += 1; }
    fn toggle_client_mouse(&mut self, new_dest: c_int, old_dest: keydest_t) {
        self.mouse_toggles.push((new_dest, old_dest));
    }
    fn enable_text_input(&mut self, enable: bool, force: bool) {
        self.text_inputs.push((enable, force));
    }
    fn set_active_menu(&mut self, on: bool) { self.menus.push(on); }
    fn set_refdef_paused(&mut self, paused: bool) {
        self.paused_sets.push(paused);
        self.paused = paused;
    }
    fn host_error(&mut self, msg: &str) { self.host_errors.push(msg.to_string()); }
}

fn defaults() -> KeyState {
    let mut ks = KeyState::new();
    let mut fake = Fake::new();
    ks.Key_Init(&mut fake);
    ks
}

// ---------------------------------------------------------------- таблица

#[test]
fn keynames_table_shape() {
    // 91 запись (+ терминатор NULL в C, здесь его нет в срезе)
    assert_eq!(KEYNAMES.len(), 91);
    assert_eq!(KEYNAMES[0].name, "TAB");
    assert_eq!(KEYNAMES[0].keynum, K_TAB);
    assert_eq!(KEYNAMES[0].binding, "");
    let last = KEYNAMES.last().unwrap();
    assert_eq!(last.name, "SEMICOLON");
    assert_eq!(last.keynum, ';' as c_int);
    // порядок C сохранён, в т.ч. "перепутанная" мышь из keydefs.h
    let mouse2 = KEYNAMES.iter().find(|k| k.name == "MOUSE2").unwrap();
    let mouse3 = KEYNAMES.iter().find(|k| k.name == "MOUSE3").unwrap();
    assert_eq!((mouse2.keynum, mouse3.keynum), (243, 242));
    assert!(KEYNAMES.iter().position(|k| k.name == "MOUSE2").unwrap()
        < KEYNAMES.iter().position(|k| k.name == "MOUSE3").unwrap());
    // все keynum внутри 0..=255 и уникальны, default-биндинги — как в C
    let mut seen = std::collections::HashSet::new();
    for kn in KEYNAMES {
        assert!((0..=255).contains(&kn.keynum), "{}", kn.name);
        assert!(seen.insert(kn.keynum), "dup {}", kn.name);
    }
    let bind = |n: &str| KEYNAMES.iter().find(|k| k.name == n).unwrap().binding;
    assert_eq!(bind("ESCAPE"), "cancelselect");
    assert_eq!(bind("SPACE"), "+moveup");
    assert_eq!(bind("F1"), "cmd help");
    assert_eq!(bind("MOUSE1"), "+attack");
    assert_eq!(bind("MOUSE2"), "+attack2");
    assert_eq!(bind("PAUSE"), "pause");
    assert_eq!(bind("KP_PLUS"), "");
    assert_eq!(KEY_COMMANDS.len(), 6);
    assert_eq!(KEY_COMMANDS[0].0, "bind");
    assert_eq!(KEY_COMMANDS[5].0, "makehelp");
}

#[test]
fn keydefs_constants() {
    assert_eq!(K_TAB, 9);
    assert_eq!(K_ENTER, 13);
    assert_eq!(K_ESCAPE, 27);
    assert_eq!(K_SPACE, 32);
    assert_eq!(K_BACKSPACE, 127);
    assert_eq!(K_F12, 146);
    assert_eq!(K_CAPSLOCK, 175);
    assert_eq!(K_JOY1, 203);
    assert_eq!(K_A_BUTTON, 207);
    assert_eq!(K_LSTICK, 216);
    assert_eq!(K_AUX32, 238);
    assert_eq!(K_MWHEELDOWN, 239);
    assert_eq!(K_MWHEELUP, 240);
    assert_eq!(K_MOUSE1, 241);
    assert_eq!(K_PAUSE, 255);
    assert_eq!(keydest_t::key_console.as_c_int(), 0);
    assert_eq!(keydest_t::from_c_int(3), Some(keydest_t::key_message));
    assert_eq!(keydest_t::from_c_int(4), None);
    assert_eq!(keydest_t::from_c_int(-1), None);
}

// -------------------------------------------------- string <-> keynum

#[test]
fn string_to_keynum_cases() {
    assert_eq!(Key_StringToKeynum(""), -1);
    assert_eq!(Key_StringToKeynum("a"), 97);
    assert_eq!(Key_StringToKeynum("A"), 65); // одиночный символ — как есть
    assert_eq!(Key_StringToKeynum(";"), 59);
    assert_eq!(Key_StringToKeynum("`"), 96);
    assert_eq!(Key_StringToKeynum("TAB"), K_TAB);
    assert_eq!(Key_StringToKeynum("tab"), K_TAB); // Q_stricmp
    assert_eq!(Key_StringToKeynum("Mouse1"), K_MOUSE1);
    assert_eq!(Key_StringToKeynum("ESCAPE"), K_ESCAPE);
    assert_eq!(Key_StringToKeynum("KP_HOME"), K_KP_HOME);
    assert_eq!(Key_StringToKeynum("SEMICOLON"), ';' as c_int);
    assert_eq!(Key_StringToKeynum("PAUSE"), K_PAUSE);
    assert_eq!(Key_StringToKeynum("LTRIGGER"), K_JOY1);
    assert_eq!(Key_StringToKeynum("NOPE"), -1);
    assert_eq!(Key_StringToKeynum("F13"), -1);
    assert_eq!(Key_StringToKeynum("TA"), -1);
}

#[test]
fn string_to_keynum_hex_quirks() {
    assert_eq!(Key_StringToKeynum("0x1b"), 27);
    assert_eq!(Key_StringToKeynum("0xff"), 255);
    assert_eq!(Key_StringToKeynum("0x00"), 0);
    // только нижний регистр цифр: 'A'/'F' дают 0 (квирк C)
    assert_eq!(Key_StringToKeynum("0xAB"), 0);
    assert_eq!(Key_StringToKeynum("0xzz"), 0);
    assert_eq!(Key_StringToKeynum("0x1G"), 16);
    // не ровно 4 байта или не "0x" — не hex
    assert_eq!(Key_StringToKeynum("0x1"), -1);
    assert_eq!(Key_StringToKeynum("0x123"), -1);
    assert_eq!(Key_StringToKeynum("0X1b"), -1);
}

#[test]
fn keynum_to_string_cases() {
    assert_eq!(Key_KeynumToString(-1), "<KEY NOT FOUND>");
    assert_eq!(Key_KeynumToString(-5), "<OUT OF RANGE>");
    assert_eq!(Key_KeynumToString(256), "<OUT OF RANGE>");
    assert_eq!(Key_KeynumToString(1000), "<OUT OF RANGE>");
    assert_eq!(Key_KeynumToString('a' as c_int), "a");
    assert_eq!(Key_KeynumToString('~' as c_int), "~");
    assert_eq!(Key_KeynumToString('`' as c_int), "`");
    assert_eq!(Key_KeynumToString(32), "SPACE"); // не >32 — имя из таблицы
    assert_eq!(Key_KeynumToString(K_TAB), "TAB");
    assert_eq!(Key_KeynumToString(K_ESCAPE), "ESCAPE");
    assert_eq!(Key_KeynumToString(K_BACKSPACE), "BACKSPACE");
    assert_eq!(Key_KeynumToString(K_DEL), "DEL");
    assert_eq!(Key_KeynumToString(K_UPARROW), "UPARROW");
    assert_eq!(Key_KeynumToString(K_MOUSE1), "MOUSE1");
    assert_eq!(Key_KeynumToString(K_PAUSE), "PAUSE");
    assert_eq!(Key_KeynumToString(K_JOY1), "LTRIGGER");
    assert_eq!(Key_KeynumToString(';' as c_int), "SEMICOLON"); // ';' исключён из printable
    assert_eq!(Key_KeynumToString('"' as c_int), "0x22"); // '"' исключён
    assert_eq!(Key_KeynumToString(0), "0x00");
    assert_eq!(Key_KeynumToString(K_KP_NUMLOCK), "0xb0"); // имени нет в таблице
    assert_eq!(Key_KeynumToString(239), "MWHEELDOWN");
    assert_eq!(Key_KeynumToString(240), "MWHEELUP");
}

#[test]
fn keyname_roundtrip_spot_checks() {
    for name in [
        "TAB", "ENTER", "ESCAPE", "SPACE", "BACKSPACE", "UPARROW", "ALT", "CTRL",
        "SHIFT", "CAPSLOCK", "F1", "F12", "INS", "DEL", "PGDN", "END", "MOUSE1",
        "MOUSE2", "MOUSE5", "MWHEELUP", "MWHEELDOWN", "KP_HOME", "KP_5", "KP_PLUS",
        "PAUSE", "A_BUTTON", "BACK", "STICK2", "L2_BUTTON", "Z_BUTTON", "AUX16",
        "AUX32", "LTRIGGER", "RTRIGGER", "JOY4", "SEMICOLON",
    ] {
        let num = Key_StringToKeynum(name);
        assert!(num >= 0, "{name}");
        assert_eq!(Key_KeynumToString(num), name, "roundtrip {name}");
        // и регистронезависимо
        assert_eq!(Key_StringToKeynum(&name.to_lowercase()), num);
    }
    // одиночные printable-символы тоже roundtrip'ятся
    for ch in ['a', 'Z', '1', ' ', '~', '`', '\''] {
        if ch == ' ' {
            continue; // 32 -> "SPACE", это отдельно
        }
        let num = Key_StringToKeynum(&ch.to_string());
        assert_eq!(Key_KeynumToString(num), ch.to_string());
    }
    assert_eq!(Key_KeynumToString(Key_StringToKeynum(" ")), "SPACE");
}

// ------------------------------------------------------------- биндинги

#[test]
fn init_defaults_and_registration() {
    let mut ks = KeyState::new();
    let mut fake = Fake::new();
    ks.Key_Init(&mut fake);
    assert_eq!(ks.key_dest, keydest_t::key_console);
    let names: Vec<&str> = fake.registered.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, vec!["bind", "unbind", "unbindall", "resetkeys", "bindlist", "makehelp"]);
    assert_eq!(fake.registered[0].1, "binds a command to the specified key in bindmap");

    assert_eq!(ks.Key_GetBinding(K_ESCAPE), Some("cancelselect"));
    assert_eq!(ks.Key_GetBinding(K_SPACE), Some("+moveup"));
    assert_eq!(ks.Key_GetBinding(K_UPARROW), Some("+forward"));
    assert_eq!(ks.Key_GetBinding(K_F1), Some("cmd help"));
    assert_eq!(ks.Key_GetBinding(K_MOUSE1), Some("+attack"));
    assert_eq!(ks.Key_GetBinding(K_MOUSE2), Some("+attack2"));
    assert_eq!(ks.Key_GetBinding(K_PAUSE), Some("pause"));
    assert_eq!(ks.Key_GetBinding(K_TAB), None); // default "" не хранится
    assert_eq!(ks.Key_GetBinding(';' as c_int), None);
    assert_eq!(ks.Key_GetBinding(K_F9), None);
    assert_eq!(ks.Key_IsBind(K_SPACE), Some("+moveup"));
    assert_eq!(ks.Key_IsBind(-1), None);
    assert_eq!(ks.Key_GetBinding(-1), None);
    assert_eq!(ks.Key_GetBinding(256), None);
}

#[test]
fn set_binding_rules() {
    let mut ks = defaults();
    // -1 и вне диапазона — no-op без паники
    ks.Key_SetBinding(-1, "+x");
    ks.Key_SetBinding(256, "+x");
    ks.Key_SetBinding(-2, "+x");

    // пустая строка снимает биндинг
    ks.Key_SetBinding(K_F9, "savequick");
    assert_eq!(ks.Key_GetBinding(K_F9), Some("savequick"));
    ks.Key_SetBinding(K_F9, "");
    assert_eq!(ks.Key_GetBinding(K_F9), None);

    // ESC нельзя переназначить, пока он занят (дефолт cancelselect)
    ks.Key_SetBinding(K_ESCAPE, "foo");
    assert_eq!(ks.Key_GetBinding(K_ESCAPE), Some("cancelselect"));
    ks.Key_SetBinding(K_ESCAPE, "");
    assert_eq!(ks.Key_GetBinding(K_ESCAPE), Some("cancelselect"));

    // на пустом состоянии ESC, наоборот, привязывается (ветка внутри if(binding))
    let mut fresh = KeyState::new();
    fresh.Key_SetBinding(K_ESCAPE, "foo");
    assert_eq!(fresh.Key_GetBinding(K_ESCAPE), Some("foo"));
}

#[test]
fn set_binding_changed_flag() {
    let mut ks = defaults(); // host_state == HOST_INIT после new()
    assert_eq!(ks.host_state, host_state::HOST_INIT);
    ks.Key_SetBinding(K_F9, "savequick"); // биндинга не было — флага нет никогда
    assert!(!ks.keybind_changed);

    ks.host_state = host_state::HOST_FRAME;
    ks.Key_SetBinding(K_F9, "loadquick"); // смена значения
    assert!(ks.keybind_changed);

    ks.keybind_changed = false;
    ks.Key_SetBinding(K_F9, "LOADQUICK"); // то же, другой регистр: Q_stricmp == 0
    assert!(!ks.keybind_changed);
    assert_eq!(ks.Key_GetBinding(K_F9), Some("LOADQUICK")); // строка заменена

    ks.keybind_changed = false;
    ks.Key_SetBinding(K_F9, ""); // снятие при HOST_FRAME тоже флаг
    assert!(ks.keybind_changed);
    assert_eq!(ks.Key_GetBinding(K_F9), None);
}

#[test]
fn get_key_lookup() {
    let ks = defaults();
    // первый снизу вверх: CTRL (133, "+attack") раньше MOUSE1 (241)
    assert_eq!(ks.Key_GetKey(Some("+attack")), K_CTRL);
    assert_eq!(ks.Key_GetKey(Some("+ATTACK")), K_CTRL);
    assert_eq!(ks.Key_GetKey(Some("+forward")), K_UPARROW);
    assert_eq!(ks.Key_GetKey(Some("cancelselect")), K_ESCAPE);
    assert_eq!(ks.Key_GetKey(Some("nope")), -1);
    assert_eq!(ks.Key_GetKey(Some("")), -1);
    assert_eq!(ks.Key_GetKey(None), -1);
}

#[test]
fn bind_f_cases() {
    let mut ks = defaults();
    let mut fake = Fake::new();

    ks.Key_Bind_f(&["bind"], &mut fake);
    assert_eq!(fake.msgs, vec!["Usage: bind <key> [command] : attach a command to a key\n"]);
    fake.msgs.clear();

    ks.Key_Bind_f(&["bind", "NOPEKEY"], &mut fake);
    assert_eq!(fake.msgs, vec!["\"NOPEKEY\" isn't a valid key\n"]);
    fake.msgs.clear();

    // _force_write: только флаг, без сообщения
    ks.keybind_changed = false;
    ks.Key_Bind_f(&["bind", "_force_write"], &mut fake);
    assert!(ks.keybind_changed);
    assert!(fake.msgs.is_empty());

    // запрос без биндинга
    ks.Key_Bind_f(&["bind", "F9"], &mut fake);
    assert_eq!(fake.msgs, vec!["\"F9\" is not bound\n"]);
    fake.msgs.clear();

    // новые биндинги: одна команда и мульти-аргументы через пробел
    ks.Key_Bind_f(&["bind", "F9", "savequick"], &mut fake);
    assert_eq!(ks.Key_GetBinding(K_F9), Some("savequick"));
    ks.Key_Bind_f(&["bind", "F9", "say", "hello", "world"], &mut fake);
    assert_eq!(ks.Key_GetBinding(K_F9), Some("say hello world"));
    ks.Key_Bind_f(&["bind", "x", "+jump"], &mut fake);
    assert_eq!(ks.Key_GetBinding('x' as c_int), Some("+jump"));

    // запрос существующего: имя ключа — как напечатано пользователем
    ks.Key_Bind_f(&["bind", "f9"], &mut fake);
    assert_eq!(fake.msgs, vec!["\"f9\" = \"say hello world\"\n"]);
}

#[test]
fn unbind_f_cases() {
    let mut ks = defaults();
    let mut fake = Fake::new();

    ks.Key_Unbind_f(&["unbind"], &mut fake);
    assert_eq!(fake.msgs, vec!["Usage: unbind <key> : remove commands from a key\n"]);
    fake.msgs.clear();
    ks.Key_Unbind_f(&["unbind", "a", "b"], &mut fake);
    assert_eq!(fake.msgs.len(), 1);
    fake.msgs.clear();

    ks.Key_Unbind_f(&["unbind", "NOPE"], &mut fake);
    assert_eq!(fake.msgs, vec!["\"NOPE\" isn't a valid key\n"]);
    fake.msgs.clear();

    ks.Key_Unbind_f(&["unbind", "ESCAPE"], &mut fake);
    assert_eq!(fake.msgs, vec!["Can't unbind ESCAPE key\n"]);
    assert_eq!(ks.Key_GetBinding(K_ESCAPE), Some("cancelselect"));
    fake.msgs.clear();

    ks.Key_Unbind_f(&["unbind", "SPACE"], &mut fake);
    assert!(fake.msgs.is_empty());
    assert_eq!(ks.Key_GetBinding(K_SPACE), None);
}

#[test]
fn unbindall_and_reset() {
    let mut ks = defaults();
    ks.Key_SetBinding(K_F9, "savequick");
    ks.Key_Unbindall_f();
    assert_eq!(ks.Key_GetBinding(K_F9), None);
    assert_eq!(ks.Key_GetBinding(K_SPACE), None);
    assert_eq!(ks.Key_GetBinding(K_ESCAPE), Some("cancelselect")); // ESC не трогаем

    ks.Key_SetBinding(K_SPACE, "junk");
    ks.Key_SetBinding(K_F9, "savequick");
    ks.Key_Reset_f();
    assert_eq!(ks.Key_GetBinding(K_SPACE), Some("+moveup"));
    assert_eq!(ks.Key_GetBinding(K_F9), None);
    assert_eq!(ks.Key_GetBinding(K_ESCAPE), Some("cancelselect")); // переживает reset
}

#[test]
fn write_bindings_and_escape() {
    let mut ks = defaults();
    let out = ks.Key_WriteBindings();
    assert!(out.starts_with("unbindall\n"));
    assert!(out.contains("bind SPACE \"+moveup\"\n"));
    assert!(out.contains("bind ESCAPE \"cancelselect\"\n"));
    assert!(out.contains("bind F1 \"cmd help\"\n"));
    assert!(out.contains("bind MOUSE1 \"+attack\"\n"));
    assert!(!out.contains("bind TAB"));
    // roundtrip через парсер C: bind-строки читаются нашими же функциями
    for line in out.lines().skip(1) {
        let mut it = line.splitn(3, ' ');
        assert_eq!(it.next(), Some("bind"));
        let key = it.next().unwrap();
        let rest = it.next().unwrap();
        assert!(Key_StringToKeynum(key) >= 0, "{line}");
        assert!(rest.starts_with('"') && rest.ends_with('"'), "{line}");
    }

    // экранирование кавычек
    ks.Key_SetBinding(K_F9, "say \"hi\"");
    let out = ks.Key_WriteBindings();
    assert!(out.contains("bind F9 \"say \\\"hi\\\"\"\n"), "{out}");

    // Com_EscapeCommand: scripting удваивает $
    assert_eq!(Com_EscapeCommand("a\"b$c", false, 256), "a\\\"b$c");
    assert_eq!(Com_EscapeCommand("a\"b$c", true, 256), "a\\\"b$$c");
    assert_eq!(com_escape_command("a$b", true), "a$$b");
    // усечение по len как в C (while len > 1)
    assert_eq!(Com_EscapeCommand("ab\"c", false, 3), "ab");
    assert_eq!(Com_EscapeCommand("ab\"c", false, 0), "");

    // scripting-вариант в write bindings
    ks.Key_SetBinding(K_F9, "echo $x");
    let out = ks.write_bindings_with_scripting(true);
    assert!(out.contains("bind F9 \"echo $$x\"\n"), "{out}");
}

#[test]
fn bindlist_cases() {
    let mut ks = KeyState::new();
    let mut fake = Fake::new();
    ks.Key_Bindlist_f(&mut fake);
    assert!(fake.msgs.is_empty());

    ks.init_defaults();
    let lines = ks.bindlist_lines();
    assert!(lines.iter().any(|l| l == "SPACE \"+moveup\"\n"));
    assert!(lines.iter().any(|l| l == "ESCAPE \"cancelselect\"\n"));
    assert!(!lines.iter().any(|l| l.starts_with("TAB")));
    ks.Key_Bindlist_f(&mut fake);
    assert_eq!(fake.msgs.len(), lines.len());
    assert_eq!(fake.msgs, lines);
}

// ------------------------------------------------- разбор +cmd/-cmd

#[test]
fn parse_key_up_commands_cases() {
    assert_eq!(parse_key_up_commands(128, "+forward"), vec!["-forward 128\n"]);
    assert_eq!(
        parse_key_up_commands(128, "+forward;+back"),
        vec!["-forward 128\n", "-back 128\n"]
    );
    // пробел после ';' пропускается циклом пропуска в C
    assert_eq!(
        parse_key_up_commands(128, "+forward; +back"),
        vec!["-forward 128\n", "-back 128\n"]
    );
    // plain-команда на key-up не эмитится
    assert!(parse_key_up_commands(152, "centerview").is_empty());
    assert!(parse_key_up_commands(0, "").is_empty());
    // +сегмент включает keyevent: следующий plain эмитится как down-only
    assert_eq!(
        parse_key_up_commands(241, "+attack;stop"),
        vec!["-attack 241\n", "stop", "\n"]
    );
    // plain перед + не эмитится, + эмитится
    assert_eq!(
        parse_key_up_commands(241, "say hi;+attack"),
        vec!["-attack 241\n"]
    );
    // ведущий сегмент из пробела: пустой plain до ';' отбрасывается
    assert_eq!(parse_key_up_commands(42, " ;+jump"), vec!["-jump 42\n"]);
}

#[test]
fn parse_key_down_plus_commands_cases() {
    assert_eq!(parse_key_down_plus_commands(241, "+attack"), vec!["+attack 241\n"]);
    assert_eq!(
        parse_key_down_plus_commands(241, "+attack;+attack2"),
        vec!["+attack 241\n", "+attack2 241\n"]
    );
    assert_eq!(
        parse_key_down_plus_commands(241, "+attack;stop"),
        vec!["+attack 241\n", "stop", "\n"]
    );
    // trailing ';' — в C цикл пропуска съедает ';' и '\0' уходит в
    // append+break без финального flush: только первый сегмент
    let v = parse_key_down_plus_commands(241, "+attack;");
    assert_eq!(v, vec!["+attack 241\n"]);
}

#[test]
fn add_key_up_commands_hook() {
    let ks = defaults();
    let mut fake = Fake::new();
    ks.Key_AddKeyUpCommands(K_SPACE, None, &mut fake);
    assert!(fake.cbuf.is_empty());
    ks.Key_AddKeyUpCommands(K_SPACE, Some("+moveup"), &mut fake);
    assert_eq!(fake.cbuf, vec!["-moveup 32\n"]);
    ks.Key_AddKeyUpCommands(K_END, Some("centerview"), &mut fake);
    assert_eq!(fake.cbuf.len(), 1); // plain на up — ничего
}

// ------------------------------------------------------------ Key_Event

#[test]
fn key_event_console_toggle_key() {
    let mut ks = defaults();
    ks.key_dest = keydest_t::key_game;
    let mut fake = Fake::new();

    ks.Key_Event('`' as c_int, true, &mut fake);
    assert_eq!(fake.toggles, 1);
    assert!(ks.Key_IsDown('`' as c_int));
    // vgui/touch получают событие до проверки console-key
    assert_eq!(fake.vgui, vec![('`' as c_int, 1)]);
    assert_eq!(fake.touch, vec![('`' as c_int, true)]);

    // отпускание консоли не тогглит
    ks.Key_Event('`' as c_int, false, &mut fake);
    assert_eq!(fake.toggles, 1);
    assert_eq!(ks.keys['`' as usize].repeats, 0);

    // в typing-режиме (message) ` не тогглит даже в down
    ks.key_dest = keydest_t::key_message;
    ks.Key_Event('~' as c_int, true, &mut fake);
    assert_eq!(fake.toggles, 1);

    // '~' в console-dest тогглит
    ks.key_dest = keydest_t::key_console;
    ks.Key_Event('~' as c_int, true, &mut fake);
    assert_eq!(fake.toggles, 2);
}

#[test]
fn key_event_autorepeat_rules() {
    let mut ks = defaults();
    ks.key_dest = keydest_t::key_game;
    let mut fake = Fake::new();
    let x = 'x' as c_int;

    ks.Key_Event(x, true, &mut fake);
    ks.Key_Event(x, true, &mut fake); // autorepeat в game — игнор до vgui
    assert_eq!(fake.vgui.len(), 1);
    assert_eq!(ks.keys[x as usize].repeats, 2);

    // BACKSPACE и PAUSE исключены из правила
    ks.Key_Event(K_BACKSPACE, true, &mut fake);
    ks.Key_Event(K_BACKSPACE, true, &mut fake);
    assert_eq!(fake.vgui.len(), 3);
    ks.Key_Event(K_PAUSE, true, &mut fake);
    ks.Key_Event(K_PAUSE, true, &mut fake);
    assert_eq!(fake.vgui.len(), 5);

    // отпускание сбрасывает repeats
    ks.Key_Event(x, false, &mut fake);
    assert_eq!(ks.keys[x as usize].repeats, 0);
    assert!(!ks.Key_IsDown(x));

    // в console-dest autorepeat не режется
    ks.key_dest = keydest_t::key_console;
    let before = fake.vgui.len();
    ks.Key_Event(x, true, &mut fake);
    ks.Key_Event(x, true, &mut fake);
    assert_eq!(fake.vgui.len(), before + 2);
}

#[test]
fn key_event_out_of_range() {
    let mut ks = defaults();
    let mut fake = Fake::new();
    ks.Key_Event(256, true, &mut fake);
    ks.Key_Event(-2, false, &mut fake);
    ks.Key_Event(-1, true, &mut fake);
    assert_eq!(fake.dev_msgs.len(), 3);
    assert!(fake.dev_msgs[0].contains("Keynum 256 out of range"));
    assert!(fake.vgui.is_empty() && fake.cbuf.is_empty());
}

#[test]
fn key_event_game_down_up_plus_binding() {
    let mut ks = defaults();
    ks.key_dest = keydest_t::key_game;
    let mut fake = Fake::new();

    ks.Key_Event(K_SPACE, true, &mut fake);
    assert_eq!(fake.client_events, vec![(true, K_SPACE, Some("+moveup".to_string()))]);
    assert_eq!(fake.cbuf, vec!["+moveup 32\n"]);

    ks.Key_Event(K_SPACE, false, &mut fake);
    assert_eq!(fake.client_events.len(), 2);
    assert_eq!(fake.client_events[1], (false, K_SPACE, Some("+moveup".to_string())));
    assert_eq!(fake.cbuf, vec!["+moveup 32\n", "-moveup 32\n"]);
}

#[test]
fn key_event_game_plain_binding() {
    let mut ks = defaults();
    ks.key_dest = keydest_t::key_game;
    let mut fake = Fake::new();

    ks.Key_Event(K_END, true, &mut fake); // centerview, без '+'
    assert_eq!(fake.cbuf, vec!["centerview", "\n"]);

    ks.Key_Event(K_END, false, &mut fake);
    assert_eq!(fake.client_events.len(), 2); // up уходит клиенту
    assert_eq!(fake.cbuf.len(), 2); // но plain на up не повторяется
}

#[test]
fn key_event_client_handled_skips_binding() {
    let mut ks = defaults();
    ks.key_dest = keydest_t::key_game;
    let mut fake = Fake::new();
    fake.client_ret = false; // C: !pfnKey_Event -> "handled in client.dll"
    ks.Key_Event(K_SPACE, true, &mut fake);
    assert_eq!(fake.client_events.len(), 1);
    assert!(fake.cbuf.is_empty());
}

#[test]
fn key_event_up_commands_in_console_mode() {
    let mut ks = defaults();
    ks.key_dest = keydest_t::key_console;
    let mut fake = Fake::new();

    ks.Key_Event(K_SPACE, true, &mut fake);
    assert_eq!(fake.console_keys, vec![K_SPACE]);
    assert!(fake.cbuf.is_empty());
    assert!(fake.client_events.is_empty());

    // отпускание +cmd всё равно даёт "-moveup 32" (и в консоли)
    ks.Key_Event(K_SPACE, false, &mut fake);
    assert_eq!(fake.cbuf, vec!["-moveup 32\n"]);
}

#[test]
fn key_event_message_and_console_dispatch() {
    let mut ks = defaults();
    let mut fake = Fake::new();
    ks.key_dest = keydest_t::key_message;
    ks.Key_Event('a' as c_int, true, &mut fake);
    assert_eq!(fake.message_keys, vec!['a' as c_int]);
    ks.key_dest = keydest_t::key_console;
    ks.Key_Event('b' as c_int, true, &mut fake);
    assert_eq!(fake.console_keys, vec!['b' as c_int]);
}

#[test]
fn key_event_escape_paths() {
    // console -> game, когда active и не background
    let mut ks = defaults();
    ks.key_dest = keydest_t::key_console;
    let mut fake = Fake::new();
    ks.Key_Event(K_ESCAPE, true, &mut fake);
    assert_eq!(ks.key_dest, keydest_t::key_game);
    assert_eq!(fake.mouse_toggles, vec![(keydest_t::key_game.as_c_int(), keydest_t::key_console)]);
    assert_eq!(fake.text_inputs, vec![(false, false)]);
    assert!(fake.menus.is_empty());

    // console + background -> UI_SetActiveMenu(true), dest не меняется
    let mut ks = defaults();
    ks.key_dest = keydest_t::key_console;
    let mut fake = Fake::new();
    fake.background = true;
    ks.Key_Event(K_ESCAPE, true, &mut fake);
    assert_eq!(ks.key_dest, keydest_t::key_console);
    assert_eq!(fake.menus, vec![true]);

    // menu -> UI_KeyEvent(key, true)
    let mut ks = defaults();
    ks.key_dest = keydest_t::key_menu;
    let mut fake = Fake::new();
    ks.Key_Event(K_ESCAPE, true, &mut fake);
    assert_eq!(fake.ui_keys, vec![(K_ESCAPE, true)]);

    // message -> Key_Message
    let mut ks = defaults();
    ks.key_dest = keydest_t::key_message;
    let mut fake = Fake::new();
    ks.Key_Event(K_ESCAPE, true, &mut fake);
    assert_eq!(fake.message_keys, vec![K_ESCAPE]);
}

#[test]
fn key_event_escape_game_mouse_visible() {
    let mut ks = defaults();
    ks.key_dest = keydest_t::key_game;
    let mut fake = Fake::new();
    fake.mouse = true;
    fake.state = Some(connstate_t::ca_connected);
    fake.con_vis = true;
    ks.Key_Event(K_ESCAPE, true, &mut fake);
    // уходит клиенту, затем anti-The_Swank: connected + console visible -> console
    assert_eq!(fake.client_events, vec![(true, K_ESCAPE, Some("cancelselect".to_string()))]);
    assert_eq!(ks.key_dest, keydest_t::key_console);
    assert!(fake.cbuf.is_empty());
}

#[test]
fn key_event_game_mouse_visible_blocks_normal_keys() {
    let mut ks = defaults();
    ks.key_dest = keydest_t::key_game;
    let mut fake = Fake::new();
    fake.mouse = true;
    ks.Key_Event(K_SPACE, true, &mut fake);
    assert!(fake.client_events.is_empty());
    assert!(fake.cbuf.is_empty());

    // но ESC при mouse_visible доходит до клиента (см. тест выше по цепочке)
    ks.Key_Event(K_ESCAPE, true, &mut fake);
    assert_eq!(fake.client_events.len(), 1);
}

#[test]
fn key_event_cinematic_rules() {
    let mut ks = defaults();
    ks.key_dest = keydest_t::key_game;
    let mut fake = Fake::new();
    fake.state = Some(connstate_t::ca_cinematic);

    // обычные клавиши в cinematic режутся
    ks.Key_Event(K_SPACE, true, &mut fake);
    assert!(fake.client_events.is_empty() && fake.cbuf.is_empty());

    // ESC проходит: game-ветка свитча при cinematic не срабатывает,
    // дальше cinematic-гард пропускает только ESC, binding разбирается
    ks.Key_Event(K_ESCAPE, true, &mut fake);
    assert_eq!(fake.client_events, vec![(true, K_ESCAPE, Some("cancelselect".to_string()))]);
    assert_eq!(fake.cbuf, vec!["cancelselect", "\n"]);
}

#[test]
fn key_event_menu_printable_with_shift() {
    let mut ks = defaults();
    ks.key_dest = keydest_t::key_menu;
    let mut fake = Fake::new();

    ks.Key_Event(K_SHIFT, true, &mut fake);
    assert_eq!(fake.text_inputs, vec![(true, false)]); // !use_text_api -> EnableTextInput(true,false)
    assert!(fake.ui_chars.is_empty()); // 134 > 'z'

    ks.Key_Event('a' as c_int, true, &mut fake);
    assert_eq!(fake.ui_chars, vec!['A' as c_int]); // shift: +'A'-'a' = -32

    ks.Key_Event(K_SHIFT, false, &mut fake);
    ks.Key_Event('a' as c_int, false, &mut fake);
    assert_eq!(fake.ui_chars.len(), 1); // up не даёт char
    assert_eq!(fake.ui_keys.last().unwrap(), &('a' as c_int, false));

    // use_text_api: ни char, ни EnableTextInput в меню
    let mut ks = defaults();
    ks.key_dest = keydest_t::key_menu;
    let mut fake = Fake::new();
    fake.use_text_api = true;
    ks.Key_Event('a' as c_int, true, &mut fake);
    assert!(fake.ui_chars.is_empty());
    assert!(fake.text_inputs.is_empty());
    assert_eq!(fake.ui_keys, vec![('a' as c_int, true)]);
}

#[test]
fn key_event_menu_keyup_plus_still_releases() {
    // Menu-ветка возвращает раньше !down-обработки: -cmd при up в меню
    // в C НЕ эмитится из Key_Event (комментарий про menu mode относится
    // к тому, что up-ветка стоит ниже menu-гарда)... проверяем как есть:
    // menu key-up уходит только в UI.
    let mut ks = defaults();
    ks.key_dest = keydest_t::key_menu;
    let mut fake = Fake::new();
    ks.Key_Event(K_SPACE, false, &mut fake);
    assert_eq!(fake.ui_keys, vec![(K_SPACE, false)]);
    assert!(fake.cbuf.is_empty());
}

// ------------------------------------------------------- SetKeyDest etc

#[test]
fn set_key_dest_paths() {
    let mut ks = defaults();
    let mut fake = Fake::new();
    assert!(ks.Key_SetKeyDest_c(keydest_t::key_menu.as_c_int(), &mut fake));
    assert_eq!(ks.key_dest, keydest_t::key_menu);
    assert_eq!(fake.mouse_toggles, vec![(2, keydest_t::key_console)]);
    assert_eq!(fake.text_inputs, vec![(false, false)]);

    assert!(ks.Key_SetKeyDest_c(keydest_t::key_message.as_c_int(), &mut fake));
    assert_eq!(fake.text_inputs.last().unwrap(), &(true, false));

    // невалидный dest: toggle всё равно вызван (как в C — до свитча),
    // затем Host_Error, dest не меняется
    assert!(!ks.Key_SetKeyDest_c(99, &mut fake));
    assert_eq!(ks.key_dest, keydest_t::key_message);
    assert_eq!(fake.mouse_toggles.last().unwrap(), &(99, keydest_t::key_message));
    assert_eq!(fake.host_errors, vec!["Key_SetKeyDest: wrong destination (99)\n"]);
}

#[test]
fn set_key_dest_game_xashds_hacks() {
    let mut ks = defaults();
    let mut fake = Fake::new();
    fake.xashds = true;
    fake.paused = true;
    assert!(ks.Key_SetKeyDest_c(keydest_t::key_game.as_c_int(), &mut fake));
    assert_eq!(fake.cbuf_exec, 2); // execute, insert, execute
    assert_eq!(fake.cbuf_insert, vec!["pause\n"]);
    assert_eq!(fake.paused_sets, vec![false]);
    assert!(!fake.paused);
    assert_eq!(ks.key_dest, keydest_t::key_game);

    // без паузy: один execute, paused всё равно сброшен внутри ветки
    let mut ks = defaults();
    let mut fake = Fake::new();
    fake.xashds = true;
    assert!(ks.Key_SetKeyDest_c(keydest_t::key_game.as_c_int(), &mut fake));
    assert_eq!(fake.cbuf_exec, 1);
    assert!(fake.cbuf_insert.is_empty());
    assert_eq!(fake.paused_sets, vec![false]);
}

#[test]
fn clear_states_releases_keys() {
    let mut ks = defaults();
    ks.key_dest = keydest_t::key_game;
    let mut fake = Fake::new();
    fake.has_dll = true;

    ks.Key_Event(K_SPACE, true, &mut fake);
    ks.Key_Event('x' as c_int, true, &mut fake);
    assert_eq!(fake.cbuf, vec!["+moveup 32\n"]);
    fake.cbuf.clear();
    fake.client_events.clear();

    ks.Key_ClearStates(&mut fake);
    // SPACE отпущен через Key_Event(false): клиент + "-moveup 32"
    assert!(fake.client_events.iter()
        .any(|e| *e == (false, K_SPACE, Some("+moveup".to_string()))));
    assert_eq!(fake.cbuf, vec!["-moveup 32\n"]);
    assert!(ks.keys.iter().all(|k| !k.down && k.repeats == 0));
    assert_eq!(fake.clear_states, 1);

    // без DLL клиента IN_ClearStates не дергается
    let mut ks = defaults();
    let mut fake = Fake::new();
    ks.Key_ClearStates(&mut fake);
    assert_eq!(fake.clear_states, 0);
}

#[test]
fn char_event_dispatch() {
    let mut ks = defaults();
    let mut fake = Fake::new();

    ks.key_dest = keydest_t::key_console;
    ks.CL_CharEvent('a' as c_int, &mut fake);
    assert_eq!(fake.con_chars, vec!['a' as c_int]);
    assert!(fake.ui_chars.is_empty() && fake.vgui.is_empty());

    ks.key_dest = keydest_t::key_menu;
    ks.CL_CharEvent('b' as c_int, &mut fake);
    assert_eq!(fake.ui_chars, vec!['b' as c_int]);

    ks.key_dest = keydest_t::key_game;
    ks.CL_CharEvent('c' as c_int, &mut fake);
    assert_eq!(fake.vgui, vec![('c' as c_int, 2)]);
    assert_eq!(fake.con_chars.len(), 3); // Con_CharEvent — всегда
}

#[test]
fn is_down_and_misc_accessors() {
    let mut ks = defaults();
    assert!(!ks.Key_IsDown(-1));
    assert!(!ks.Key_IsDown(256));
    assert!(!ks.Key_IsDown(K_SPACE));
    ks.keys[K_SPACE as usize].down = true;
    assert!(ks.Key_IsDown(K_SPACE));
}
