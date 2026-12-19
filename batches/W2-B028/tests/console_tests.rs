use w2_b028::*;

// ---------- helpers ----------

fn make_console(width: i32) -> Console {
    let mut c = Console::new();
    c.init();
    // charWidth=8 по умолчанию -> screen_width = width*8
    c.check_resize(width * 8, true);
    assert_eq!(c.linewidth, width);
    c
}

fn set_input(c: &mut Console, s: &str) {
    c.input.set_text(s);
    c.input.cursor = c.input.len();
}

fn submit(c: &mut Console, s: &str) -> KeyOutcome {
    set_input(c, s);
    c.key_console(
        K_ENTER,
        KeyMods::default(),
        ClientState::Active,
        &NoSource,
        &EmptyClipboard,
    )
}

struct NoSource;
impl CommandSource for NoSource {
    fn lookup_names(&self) -> Vec<String> {
        Vec::new()
    }
}

struct ListSource {
    names: Vec<String>,
}
impl CommandSource for ListSource {
    fn lookup_names(&self) -> Vec<String> {
        self.names.clone()
    }
    fn complete_argument(&self, argv0: &str, arg: &str) -> Option<String> {
        let cmd = argv0.trim_start_matches(|ch| ch == '\\' || ch == '/');
        if cmd.eq_ignore_ascii_case("map") && arg.starts_with("de_") {
            Some("de_dust2".to_string())
        } else {
            None
        }
    }
}

fn list(names: &[&str]) -> ListSource {
    ListSource {
        names: names.iter().map(|s| s.to_string()).collect(),
    }
}

fn tab(c: &mut Console, src: &dyn CommandSource) -> CompletionOutcome {
    let mut input = std::mem::take(&mut c.input);
    let out = complete_command(&mut input, src, &mut c.completion);
    c.input = input;
    out
}

#[derive(Default)]
struct CountingRenderer {
    chars: Vec<(i32, i32, u8, Rgba)>,
}
impl Renderer for CountingRenderer {
    fn draw_character(&mut self, x: i32, y: i32, ch: u8, color: Rgba) -> i32 {
        self.chars.push((x, y, ch, color));
        10
    }
    fn draw_background(&mut self, _rect: RectF, _black: bool, _alpha: u8) {}
}

fn test_font() -> ConsoleFont {
    let mut f = ConsoleFont {
        valid: true,
        has_texture: true,
        char_height: 12,
        ..Default::default()
    };
    f.char_widths = [10; 256];
    f.char_widths[b'M' as usize] = 13;
    f
}

// ---------- буфер: append / wrap / цвета / \r ---

#[test]
fn buffer_append_and_newline() {
    let mut c = make_console(10);
    c.print_str("hello\nworld", 1.0);
    // без trailing \n current остаётся на строке world
    assert_eq!(c.current_line_string(), "world");
    assert_eq!(c.line_string(c.current - 1), "hello");
}

#[test]
fn buffer_wrap_at_linewidth() {
    let mut c = make_console(10);
    c.print_str("0123456789ABCDE", 0.0); // 15 символов без \n
    assert_eq!(c.line_string(c.current - 1), "0123456789");
    assert_eq!(c.line_string(c.current), "ABCDE");
}

#[test]
fn buffer_carriage_return_overwrites() {
    let mut c = make_console(10);
    c.print_str("abcdef\rXY", 0.0);
    assert_eq!(c.current_line_string(), "XYcdef");
}

#[test]
fn buffer_color_strings() {
    let mut c = make_console(10);
    c.print_str("^2RED^7plain", 0.0);
    assert_eq!(c.current_line_string(), "REDplain");
    // цвет ^2 застрял в ячейках R,E,D
    let cell = c.cell(c.current, 0);
    assert_eq!((cell >> 8) & 7, 2);
    assert_eq!(cell & 0xFF, 'R' as i16);
    let cell2 = c.cell(c.current, 3);
    assert_eq!((cell2 >> 8) & 7, 7);
}

#[test]
fn buffer_not_initialized_ignored() {
    let mut c = Console::new();
    c.print_str("hello", 0.0);
    assert_eq!(c.current_line_string(), "");
}

#[test]
fn clear_and_string_length() {
    let mut c = make_console(10);
    c.print_str("junk", 0.0);
    c.clear();
    assert_eq!(c.current_line_string(), "");
    assert_eq!(c.display, c.current);

    assert_eq!(con_string_length(b"^2abc^7de"), 5);
    assert_eq!(con_string_length(b"^2"), 0);
    assert_eq!(con_string_length(b"a^"), 2);
    assert_eq!(con_string_length(b""), 0);
    assert_eq!(color_index(b'7'), 7);
    assert_eq!(color_index(b'9'), 1); // (9-0)&7
}

#[test]
fn page_scroll_and_top_bottom() {
    let mut c = make_console(10);
    c.print_str("l1\nl2\nl3\nl4\nl5\n", 0.0);
    c.bottom();
    assert_eq!(c.display, c.current);
    c.page_up(2);
    assert_eq!(c.display, c.current - 2);
    c.page_up(-3); // abs()
    assert_eq!(c.display, c.current - 5);
    c.page_down(2);
    assert_eq!(c.display, c.current - 3);
    c.page_down(100);
    assert_eq!(c.display, c.current);
    c.top();
    assert!(c.display <= c.totallines as i64);
    assert!(!c.visible()); // displayFrac == 0
    c.display_frac = 0.5;
    assert!(c.visible());
}

#[test]
fn resize_reflows_bottom_aligned() {
    let mut c = Console::new();
    c.init(); // linewidth 80
    assert_eq!(c.linewidth, 80);
    c.print_str("ABCDEFGHIJ\nKLMNOP\n", 0.0);
    let old_current = c.current;
    c.check_resize(10 * 8, true);
    assert_eq!(c.linewidth, 10);
    assert_eq!(c.totallines, CON_TEXTSIZE_I / 10);
    assert_eq!(c.current, (c.totallines - 1) as i64);
    assert_eq!(c.display, c.current);
    assert_eq!(c.input.width_in_chars, 10);
    // нижняя строка — пустая (была current), выше — KLMNOP, ещё выше — ABC...
    assert_eq!(c.line_string(c.current - 1), "KLMNOP");
    assert_eq!(c.line_string(c.current - 2), "ABCDEFGHIJ");
    let _ = old_current;
    // resize в тот же размер — no-op
    let cur = c.current;
    c.check_resize(10 * 8, true);
    assert_eq!(c.current, cur);
}

#[test]
fn resize_not_initialized_video_80() {
    let mut c = Console::new();
    c.check_resize(9999, false);
    assert_eq!(c.linewidth, 80);
    assert_eq!(c.totallines, CON_TEXTSIZE_I / 80);
}

// ---------- история ----------

#[test]
fn history_submit_and_navigate() {
    let mut c = make_console(20);
    let out = submit(&mut c, "cmd1");
    assert_eq!(out.action, KeyAction::Submitted);
    assert_eq!(out.cbuf, "cmd1\n");
    assert_eq!(out.echo.as_deref(), Some(">cmd1\n"));
    assert!(c.input.is_empty());
    submit(&mut c, "cmd2");
    submit(&mut c, "cmd3");
    assert_eq!(c.next_history_line, 3);
    assert_eq!(c.history_line, 3);

    let up = |c: &mut Console| {
        c.key_console(K_UPARROW, KeyMods::default(), ClientState::Active, &NoSource, &EmptyClipboard)
    };
    let down = |c: &mut Console| {
        c.key_console(K_DOWNARROW, KeyMods::default(), ClientState::Active, &NoSource, &EmptyClipboard)
    };
    assert_eq!(up(&mut c).action, KeyAction::HistoryUp);
    assert_eq!(c.input.text_str(), "cmd3");
    up(&mut c);
    assert_eq!(c.input.text_str(), "cmd2");
    up(&mut c);
    assert_eq!(c.input.text_str(), "cmd1");
    up(&mut c); // упираемся в historyLine==0
    assert_eq!(c.input.text_str(), "cmd1");
    assert_eq!(c.history_line, 0);
    down(&mut c);
    assert_eq!(c.input.text_str(), "cmd2");
    down(&mut c);
    down(&mut c);
    assert_eq!(c.input.text_str(), ""); // сохранённая пустая in-progress строка
    // дальше вниз — no-op
    assert_eq!(down(&mut c).action, KeyAction::None);
}

#[test]
fn history_preserves_in_progress_line() {
    let mut c = make_console(20);
    submit(&mut c, "saved");
    set_input(&mut c, "partial");
    c.key_console(K_UPARROW, KeyMods::default(), ClientState::Active, &NoSource, &EmptyClipboard);
    assert_eq!(c.input.text_str(), "saved");
    c.key_console(K_DOWNARROW, KeyMods::default(), ClientState::Active, &NoSource, &EmptyClipboard);
    assert_eq!(c.input.text_str(), "partial");
}

#[test]
fn history_wraps_at_64_with_c_quirk() {
    let mut c = make_console(20);
    for i in 0..70 {
        submit(&mut c, &format!("cmd{}", i));
    }
    assert_eq!(c.next_history_line, 70);
    // 64 раза Up: первый Up перезаписывает слот 70%64=6 текущей (пустой)
    // строкой — квак оригинала; останавливаемся на historyLine==6.
    for _ in 0..64 {
        c.key_console(K_UPARROW, KeyMods::default(), ClientState::Active, &NoSource, &EmptyClipboard);
    }
    assert_eq!(c.history_line, 6);
    assert_eq!(c.input.text_str(), "");
    // ещё Up — no-op (next-history == 64, условие <64 ложно)
    c.key_console(K_UPARROW, KeyMods::default(), ClientState::Active, &NoSource, &EmptyClipboard);
    assert_eq!(c.history_line, 6);
}

#[test]
fn history_ctrl_p_ctrl_n_and_shift_wheel() {
    let mut c = make_console(20);
    submit(&mut c, "one");
    submit(&mut c, "two");
    c.key_console(
        b'p' as i32,
        KeyMods { ctrl: true, shift: false },
        ClientState::Active,
        &NoSource,
        &EmptyClipboard,
    );
    assert_eq!(c.input.text_str(), "two");
    c.key_console(
        b'n' as i32,
        KeyMods { ctrl: true, shift: false },
        ClientState::Active,
        &NoSource,
        &EmptyClipboard,
    );
    assert_eq!(c.input.text_str(), "");
    c.key_console(
        K_MWHEELUP,
        KeyMods { ctrl: false, shift: true },
        ClientState::Active,
        &NoSource,
        &EmptyClipboard,
    );
    assert_eq!(c.input.text_str(), "two");
}

// ---------- Key_Console: enter-ветки, ctrl-L, скролл ----------

#[test]
fn key_console_enter_disconnected_prepends_backslash() {
    let mut c = make_console(20);
    set_input(&mut c, "quit");
    let out = c.key_console(
        K_ENTER,
        KeyMods::default(),
        ClientState::Disconnected,
        &NoSource,
        &EmptyClipboard,
    );
    assert_eq!(out.cbuf, "quit\n"); // ведущий \ срезан
    assert_eq!(out.echo.as_deref(), Some(">\\quit\n"));
    assert!(out.needs_screen_update);
}

#[test]
fn key_console_enter_slash_and_active() {
    let mut c = make_console(20);
    set_input(&mut c, "/quit");
    let out = c.key_console(
        K_ENTER,
        KeyMods::default(),
        ClientState::Active,
        &NoSource,
        &EmptyClipboard,
    );
    assert_eq!(out.cbuf, "quit\n");
    assert_eq!(out.echo.as_deref(), Some(">/quit\n"));
    assert!(!out.needs_screen_update);

    // Active без слэша — как есть
    let out = submit(&mut c, "god");
    assert_eq!(out.cbuf, "god\n");
}

#[test]
fn key_console_ctrl_l_and_paging_keys() {
    let mut c = make_console(10);
    c.print_str("a\nb\nc\nd\ne\n", 0.0);
    let base_display = c.display;
    let out = c.key_console(
        b'l' as i32,
        KeyMods { ctrl: true, shift: false },
        ClientState::Active,
        &NoSource,
        &EmptyClipboard,
    );
    assert_eq!(out.action, KeyAction::Cleared);
    assert_eq!(out.cbuf, "clear\n");

    let out = c.key_console(K_PGUP, KeyMods::default(), ClientState::Active, &NoSource, &EmptyClipboard);
    assert_eq!(out.action, KeyAction::PageUp);
    assert_eq!(c.display, base_display - 2);
    c.key_console(K_MWHEELDOWN, KeyMods { ctrl: true, shift: false }, ClientState::Active, &NoSource, &EmptyClipboard);
    assert_eq!(c.display, base_display); // wheel+ctrl = 8 вниз от -2, но display клампится к current
    let out = c.key_console(
        K_HOME,
        KeyMods { ctrl: true, shift: false },
        ClientState::Active,
        &NoSource,
        &EmptyClipboard,
    );
    assert_eq!(out.action, KeyAction::Top);
    let out = c.key_console(
        K_END,
        KeyMods { ctrl: true, shift: false },
        ClientState::Active,
        &NoSource,
        &EmptyClipboard,
    );
    assert_eq!(out.action, KeyAction::Bottom);
    assert_eq!(c.display, c.current);
}

// ---------- редактирование поля ----------

#[test]
fn field_insert_backspace_delete_arrows() {
    let clip = EmptyClipboard;
    let mut f = Field::new(20);
    let mut over = false;
    for b in b"hello" {
        field_char_event(&mut f, *b as i32, &mut over, &clip);
    }
    assert_eq!(f.text_str(), "hello");
    assert_eq!(f.cursor, 5);
    field_key_down(&mut f, K_LEFTARROW, KeyMods::default(), &mut over, &clip, UtfContext::default());
    field_key_down(&mut f, K_LEFTARROW, KeyMods::default(), &mut over, &clip, UtfContext::default());
    assert_eq!(f.cursor, 3);
    field_char_event(&mut f, 'X' as i32, &mut over, &clip);
    assert_eq!(f.text_str(), "helXlo");
    field_key_down(&mut f, K_BACKSPACE, KeyMods::default(), &mut over, &clip, UtfContext::default());
    assert_eq!(f.text_str(), "hello");
    assert_eq!(f.cursor, 3);
    field_key_down(&mut f, K_DEL, KeyMods::default(), &mut over, &clip, UtfContext::default());
    assert_eq!(f.text_str(), "helo"); // удалён символ под курсором (l)
    field_key_down(&mut f, K_HOME, KeyMods::default(), &mut over, &clip, UtfContext::default());
    assert_eq!(f.cursor, 0);
    field_key_down(&mut f, K_END, KeyMods::default(), &mut over, &clip, UtfContext::default());
    assert_eq!(f.cursor, 4);
    field_key_down(
        &mut f,
        b'a' as i32,
        KeyMods { ctrl: true, shift: false },
        &mut over,
        &clip,
        UtfContext::default(),
    );
    assert_eq!(f.cursor, 0);
    field_key_down(
        &mut f,
        b'e' as i32,
        KeyMods { ctrl: true, shift: false },
        &mut over,
        &clip,
        UtfContext::default(),
    );
    assert_eq!(f.cursor, 4);
}

#[test]
fn field_ctrl_a_e_via_char_event_and_scroll() {
    let clip = EmptyClipboard;
    let mut f = Field::new(5);
    let mut over = false;
    // ctrl-e (5) на пустом поле: scroll = 0-5 = -5 (квак сохранён)
    field_char_event(&mut f, 5, &mut over, &clip);
    assert_eq!(f.scroll, -5);
    // ctrl-a (1): cursor=0 scroll=0
    field_char_event(&mut f, 1, &mut over, &clip);
    assert_eq!((f.cursor, f.scroll), (0, 0));
    // вставка длиннее ширины крутит scroll
    for b in b"abcdefg" {
        field_char_event(&mut f, *b as i32, &mut over, &clip);
    }
    assert_eq!(f.text_str(), "abcdefg");
    assert!(f.scroll >= 2);
    // ctrl-c (3) чистит поле
    field_char_event(&mut f, 3, &mut over, &clip);
    assert!(f.is_empty());
    assert_eq!((f.cursor, f.scroll), (0, 0));
}

#[test]
fn field_overstrike_toggle_and_overwrite() {
    let clip = EmptyClipboard;
    let mut f = Field::new(20);
    let mut over = false;
    for b in b"abc" {
        field_char_event(&mut f, *b as i32, &mut over, &clip);
    }
    field_key_down(&mut f, K_INS, KeyMods::default(), &mut over, &clip, UtfContext::default());
    assert!(over);
    field_key_down(&mut f, K_HOME, KeyMods::default(), &mut over, &clip, UtfContext::default());
    field_char_event(&mut f, 'X' as i32, &mut over, &clip);
    assert_eq!(f.text_str(), "Xbc"); // overstrike, не вставка
    assert_eq!(f.len(), 3);
    field_key_down(&mut f, K_INS, KeyMods::default(), &mut over, &clip, UtfContext::default());
    assert!(!over);
}

#[test]
fn field_paste_ctrl_v_and_cap_255() {
    let clip = StaticClipboard(b"pasted".to_vec());
    let mut f = Field::new(20);
    let mut over = false;
    field_char_event(&mut f, 22, &mut over, &clip); // ctrl-v
    assert_eq!(f.text_str(), "pasted");
    // shift-ins paste
    let mut f2 = Field::new(20);
    field_key_down(
        &mut f2,
        K_INS,
        KeyMods { ctrl: false, shift: true },
        &mut over,
        &clip,
        UtfContext::default(),
    );
    assert_eq!(f2.text_str(), "pasted");

    // кап 255: 300 символов — влезло 255
    let mut f3 = Field::new(1000);
    let mut over3 = false;
    let empty = EmptyClipboard;
    for _ in 0..300 {
        field_char_event(&mut f3, 'x' as i32, &mut over3, &empty);
    }
    assert_eq!(f3.len(), 255);
}

#[test]
fn field_visible_view_window() {
    let mut f = Field::new(5);
    f.set_text("abcdefghij");
    f.cursor = 10;
    f.scroll = 10;
    let view = field_visible_view(&mut f, false, false);
    // len=11 > drawLen=5 -> scroll=11-5=6, окно из 4 видимых букв + NUL
    assert_eq!(view.prestep, 6);
    assert_eq!(view.text, b"ghij".to_vec());
    assert_eq!(view.cursor_rel, 4);
    assert_eq!(view.cursor_char, 0);
    // короткая строка — prestep 0
    let mut g = Field::new(20);
    g.set_text("abc");
    g.cursor = 1;
    let v = field_visible_view(&mut g, true, false);
    assert_eq!(v.text, b"abc".to_vec());
    assert_eq!(v.hide_char, 1); // overstrike скрывает символ под курсором
    let v2 = field_visible_view(&mut g, true, true);
    assert_eq!(v2.hide_char, -1); // фаза мигания выкл
}

// ---------- UTF ----------

#[test]
fn utf_decoder_cp1251() {
    let mut dec = UtfDecoder::new(1251);
    let mut out = Vec::new();
    // "при" в UTF-8: D0 BF D1 80 D0 B8
    for b in [0xD0u8, 0xBF, 0xD1, 0x80, 0xD0, 0xB8] {
        let r = dec.force(b as i32);
        if r != 0 {
            out.push(r);
        }
    }
    assert_eq!(out, vec![0xEF, 0xF0, 0xE8]); // п р и в cp1251
    // ascii проходит напрямую
    assert_eq!(dec.force(b'a' as i32), b'a' as i32);
    // сброс нулём
    dec.force(0xD0);
    assert_eq!(dec.force(0), 0);
    assert_eq!(dec.force(b'b' as i32), b'b' as i32);
}

#[test]
fn utf_move_left_right() {
    let utf = UtfContext { utf8: true, codepage: 1251 };
    let s = "a\u{00E9}b".as_bytes(); // a + é(2 байта) + b = 4 байта
    assert_eq!(s.len(), 4);
    assert_eq!(utf_move_left(s, 3, utf), 1); // перед é
    assert_eq!(utf_move_right(s, 1, 4, utf), 3); // после é
    assert_eq!(utf_move_left(s, 1, utf), 0);
    // не-utf8: pos-1 даже при pos=0
    let no = UtfContext::default();
    assert_eq!(utf_move_left(s, 0, no), -1);
    assert_eq!(utf_move_right(s, 2, 4, no), 3);
}

#[test]
fn utf_backspace_removes_multibyte() {
    let clip = EmptyClipboard;
    let mut f = Field::new(20);
    let mut over = false;
    let utf = UtfContext { utf8: true, codepage: 1251 };
    for b in "a\u{00E9}".as_bytes() {
        field_char_event(&mut f, *b as i32, &mut over, &clip);
    }
    assert_eq!(f.len(), 3);
    field_key_down(&mut f, K_BACKSPACE, KeyMods::default(), &mut over, &clip, utf);
    assert_eq!(f.text_str(), "a");
    assert_eq!(f.cursor, 1);
}

// ---------- completion ----------

#[test]
fn completion_single_match() {
    let mut c = make_console(40);
    set_input(&mut c, "qui");
    let src = list(&["quit", "connect", "con_color"]);
    let out = tab(&mut c, &src);
    assert!(out.changed);
    assert_eq!(c.input.text_str(), "\\quit ");
    assert_eq!(c.input.cursor, 6);
}

#[test]
fn completion_case_insensitive_and_backslash_prefix() {
    let mut c = make_console(40);
    set_input(&mut c, "\\QUI");
    let src = list(&["quit"]);
    let out = tab(&mut c, &src);
    assert!(out.changed);
    assert_eq!(c.input.text_str(), "\\quit ");
}

#[test]
fn completion_multiple_shortest_and_printed() {
    let mut c = make_console(40);
    set_input(&mut c, "con");
    let src = list(&["connect", "quit", "con_color", "condump"]);
    let out = tab(&mut c, &src);
    assert!(out.changed);
    // сортировка: con_color, condump, connect; общий префикс — "con"
    assert_eq!(out.shortest_match, "con");
    assert_eq!(c.input.text_str(), "\\con");
    assert_eq!(c.input.cursor, 4);
    assert_eq!(out.printed_matches, vec!["con_color", "condump", "connect"]);
    assert_eq!(c.completion.matches.len(), 3);
}

#[test]
fn completion_no_match_and_empty_unchanged() {
    let mut c = make_console(40);
    let src = list(&["quit"]);
    set_input(&mut c, "zzz");
    let out = tab(&mut c, &src);
    assert!(!out.changed);
    assert_eq!(c.input.text_str(), "zzz");

    set_input(&mut c, "");
    let out = tab(&mut c, &src);
    assert!(!out.changed);
    assert_eq!(c.input.text_str(), "");

    // @-префикс никогда не показывается
    set_input(&mut c, "@s");
    let src2 = list(&["@secret", "quit"]);
    let out = tab(&mut c, &src2);
    assert!(!out.changed);
    assert_eq!(c.input.text_str(), "@s");
}

#[test]
fn completion_second_arg_and_third_arg_disabled() {
    let mut c = make_console(40);
    let src = list(&["map", "quit"]);
    set_input(&mut c, "map de_");
    let out = tab(&mut c, &src);
    assert!(out.second_arg);
    assert!(out.changed);
    assert_eq!(c.input.text_str(), "map de_dust2");

    // argc>=3 — completion отключён
    set_input(&mut c, "map de_dust2 extra");
    let out = tab(&mut c, &src);
    assert!(!out.changed);
    assert_eq!(c.input.text_str(), "map de_dust2 extra");
}

#[test]
fn completion_auto_complete_string_helper() {
    let src = list(&["quit"]);
    assert_eq!(auto_complete_string("qui", &src), "quit ");
    assert_eq!(auto_complete_string("", &src), "");
    assert_eq!(auto_complete_string("zzz", &src), "zzz");
}

#[test]
fn completion_via_key_console_tab() {
    let mut c = make_console(40);
    set_input(&mut c, "qui");
    let src = list(&["quit"]);
    let out = c.key_console(K_TAB, KeyMods::default(), ClientState::Active, &src, &EmptyClipboard);
    assert_eq!(out.action, KeyAction::Completed);
    assert_eq!(c.input.text_str(), "\\quit ");
}

// ---------- con_color / message / toggle / notify ----------

#[test]
fn con_color_command_cases() {
    let mut c = make_console(40);
    // argc==1 — печать текущего
    let msg = c.set_color_from_args(&["con_color".to_string()]);
    assert_eq!(msg, "\"con_color\" is 240 180 24\n");
    // argc==2 — "r g b"
    let msg = c.set_color_from_args(&["con_color".to_string(), "255 0 128".to_string()]);
    assert_eq!(msg, "");
    assert_eq!(c.color_table[7], Rgba::new(255, 0, 128, 255));
    // argc==4
    c.set_color_from_args(&[
        "con_color".to_string(),
        "1".to_string(),
        "2".to_string(),
        "300".to_string(),
    ]);
    assert_eq!(c.color_table[7], Rgba::new(1, 2, 255, 255)); // clamp
    // usage
    let msg = c.set_color_from_args(&["con_color".to_string(), "1".to_string()]);
    // argc==2 трактуется как "r g b" строка -> parse "1" как r=1,g/b старые
    assert_eq!(msg, "");
    let msg = c.set_color_from_args(&["con_color".to_string(), "1".to_string(), "2".to_string(), "3".to_string(), "4".to_string()]);
    assert_eq!(msg, "Usage: con_color \"r g b\"\n");
}

#[test]
fn message_mode_and_key_message() {
    let mut c = make_console(40);
    assert_eq!(c.message_mode(None), KeyDest::Message);
    assert_eq!(c.chat_cmd, "say");
    assert_eq!(c.message_mode(Some("radio")), KeyDest::Message);
    assert_eq!(c.chat_cmd, "radio");
    c.message_mode2();
    assert_eq!(c.chat_cmd, "say_team");

    c.chat.set_text("hello team");
    let out = c.key_message(K_ENTER, KeyMods::default(), ClientState::Active, &EmptyClipboard);
    assert_eq!(out.cbuf.as_deref(), Some("say_team \"hello team\"\n"));
    assert_eq!(out.log.as_deref(), Some("Server say \"hello team\"\n"));
    assert_eq!(out.new_dest, Some(KeyDest::Game));
    assert!(c.chat.is_empty());

    // пустой чат — без cbuf, но dest всё равно game
    let out = c.key_message(K_ENTER, KeyMods::default(), ClientState::Active, &EmptyClipboard);
    assert_eq!(out.cbuf, None);
    assert_eq!(out.new_dest, Some(KeyDest::Game));

    // escape чистит и выходит
    c.chat.set_text("draft");
    let out = c.key_message(K_ESCAPE, KeyMods::default(), ClientState::Active, &EmptyClipboard);
    assert_eq!(out.new_dest, Some(KeyDest::Game));
    assert!(c.chat.is_empty());

    // не в игре enter не отправляет
    c.chat.set_text("hi");
    let out = c.key_message(K_ENTER, KeyMods::default(), ClientState::Disconnected, &EmptyClipboard);
    assert_eq!(out.cbuf, None);
    assert!(c.chat.is_empty());
}

#[test]
fn toggle_console_decisions() {
    let mut c = make_console(40);
    // developer off
    assert_eq!(
        c.toggle_console(false, false, ClientState::Active, KeyDest::Game, false),
        None
    );
    // не в игре (disconnected)
    assert_eq!(
        c.toggle_console(true, false, ClientState::Disconnected, KeyDest::Game, false),
        None
    );
    // из меню — нельзя
    assert_eq!(
        c.toggle_console(true, false, ClientState::Active, KeyDest::Menu, false),
        None
    );
    // credits активны
    assert_eq!(
        c.toggle_console(true, true, ClientState::Active, KeyDest::Game, false),
        None
    );
    // game -> открыть, typing сброшен
    set_input(&mut c, "draft");
    assert_eq!(
        c.toggle_console(true, false, ClientState::Active, KeyDest::Game, false),
        Some(ToggleOutcome::OpenConsole)
    );
    assert!(c.input.is_empty());
    // console -> закрыть (без background — не в меню, с background — в меню)
    assert_eq!(
        c.toggle_console(true, false, ClientState::Active, KeyDest::Console, false),
        Some(ToggleOutcome::Close { activate_menu: false })
    );
    assert_eq!(
        c.toggle_console(true, false, ClientState::Active, KeyDest::Console, true),
        Some(ToggleOutcome::Close { activate_menu: true })
    );
}

#[test]
fn notify_setters_bounds_expire_color() {
    let mut c = make_console(40);
    c.nprintf(0, "hello", 10.0);
    assert_eq!(c.notify[0].text, "hello");
    assert_eq!(c.notify[0].expire, 14.0);
    assert_eq!(c.notify[0].key_dest, KeyDest::Game);
    assert!(c.draw_notify);
    // out of range игнорируется
    c.nprintf(128, "nope", 10.0);
    c.nprintf(-1, "nope", 10.0);
    assert_eq!(c.notify[0].text, "hello");

    let info = ConNPrint {
        index: 3,
        time_to_live: 2.5,
        color: [1.0, 0.5, 0.0],
    };
    c.nxprintf(&info, "nx", 10.0);
    assert_eq!(c.notify[3].expire, 12.5);
    assert_eq!(c.notify[3].color, Rgba::new(255, 127, 0, 255));

    c.ui_nprintf(0, "menu", 10.0);
    assert_eq!(c.notify[0].key_dest, KeyDest::Menu);
    assert_eq!(
        c.debug_notify_visible(11.0, KeyDest::Menu),
        vec![0]
    );
    assert_eq!(c.debug_notify_visible(11.0, KeyDest::Game), vec![3]);
    // протух целиком после expire
    assert!(c.debug_notify_visible(100.0, KeyDest::Game).is_empty());
}

#[test]
fn notify_active_lines_window() {
    let mut c = make_console(10);
    c.print_str("one\ntwo\nthree\n", 5.0);
    let lines = c.active_notify_lines(6.0, 3.0);
    // строки с times: linefeed ставит время на предыдущую строку
    assert!(!lines.is_empty());
    assert!(lines.windows(2).all(|w| w[1] == w[0] + 1));
    // через 10 секунд всё протухло при notifytime=3
    assert!(c.active_notify_lines(15.0, 3.0).is_empty());
}

// ---------- run_console / draw decision / шрифты ----------

#[test]
fn run_console_animation_and_close() {
    let mut c = make_console(40);
    c.run_console(true, KeyDest::Console, ClientState::Active, 600.0, 0.016);
    assert_eq!(c.final_frac, 0.5);
    assert!(c.display_frac > 0.0 && c.display_frac < 0.5);
    for _ in 0..1000 {
        c.run_console(true, KeyDest::Console, ClientState::Active, 600.0, 0.016);
    }
    assert_eq!(c.display_frac, 0.5);

    c.run_console(true, KeyDest::Console, ClientState::Disconnected, 600.0, 0.016);
    assert_eq!(c.final_frac, 1.0);

    c.run_console(false, KeyDest::Game, ClientState::Active, 600.0, 0.016);
    assert_eq!(c.final_frac, 0.0);

    set_input(&mut c, "draft");
    c.close();
    assert!(c.input.is_empty());
    assert_eq!(c.final_frac, 0.0);
    assert_eq!(c.display_frac, 0.0);
}

#[test]
fn draw_console_decision_branches() {
    let mut c = make_console(40);
    let base = DrawConsoleParams {
        state: ClientState::Active,
        key_dest: KeyDest::Game,
        developer: 1,
        allow_levelshots: true,
        has_background: false,
        max_frac: 0.9,
        half_frac: 0.5,
        conspeed: 600.0,
        realframetime: 0.016,
        screen_width: 40 * 8,
        gl_initialized: true,
    };
    // active, frac=0, game -> Notify
    assert_eq!(c.draw_console_decision(&base), DrawOutcome::Notify);
    // active, frac>0 -> Solid без fill
    c.display_frac = 0.3;
    assert_eq!(
        c.draw_console_decision(&base),
        DrawOutcome::Solid { frac: 0.3, fill: false }
    );
    // disconnected + developer -> Solid fill max
    let p = DrawConsoleParams { state: ClientState::Disconnected, key_dest: KeyDest::Console, ..base };
    c.display_frac = 0.0;
    assert_eq!(
        c.draw_console_decision(&p),
        DrawOutcome::Solid { frac: 0.9, fill: true }
    );
    // disconnected без developer -> None
    let p = DrawConsoleParams { developer: 0, ..p };
    assert_eq!(c.draw_console_decision(&p), DrawOutcome::None);
    // uninitialized -> None
    let p = DrawConsoleParams { state: ClientState::Uninitialized, ..base };
    assert_eq!(c.draw_console_decision(&p), DrawOutcome::None);
    // active + background + console dest -> Solid fill
    c.display_frac = 0.0;
    let p = DrawConsoleParams { has_background: true, key_dest: KeyDest::Console, ..base };
    assert_eq!(
        c.draw_console_decision(&p),
        DrawOutcome::Solid { frac: 0.9, fill: true }
    );
}

#[test]
fn font_selection_and_apply_charset() {
    assert_eq!(Console::select_font_size(2, 640), 2);
    assert_eq!(Console::select_font_size(-1, 640), 0);
    assert_eq!(Console::select_font_size(-1, 800), 1);
    assert_eq!(Console::select_font_size(-1, 1280), 2);
    assert_eq!(Console::select_font_size(9, 800), 1);

    let mut c = make_console(40);
    c.set_font(7);
    assert_eq!(c.cur_font_index, Some(2));
    c.apply_font_settings_changed("cp1251", "utf-8", 1.0);
    assert_eq!(c.utf_ctx.codepage, 1251);
    assert!(c.utf_ctx.utf8);
    assert_eq!(c.cur_font_index, None); // invalidate
    c.apply_font_settings_changed("cp1252", "cp1251", 0.0);
    assert_eq!(c.utf_ctx.codepage, 1252);
    assert!(!c.utf_ctx.utf8);
}

// ---------- рисование через Renderer (generic string / len) ----------

#[test]
fn draw_string_len_and_generic_string() {
    let font = test_font();
    let mut dec = UtfDecoder::default();
    let utf = UtfContext::default();
    let (len, h) = draw_string_len(b"^2ab", &font, &mut dec, utf);
    assert_eq!((len, h), (20, 12));
    let (len2, _) = draw_string_len(b"ab\ncde", &font, &mut dec, utf);
    assert_eq!(len2, 30);

    let mut r = CountingRenderer::default();
    let table = COLOR_TABLE_DEFAULT;
    let color = table[7];
    let n = draw_generic_string(
        &mut r, &font, 0, 0, b"^2ab", color, false, -1, &table, &mut dec, utf,
    );
    assert_eq!(n, 20);
    let chars: Vec<u8> = r.chars.iter().map(|c| c.2).collect();
    assert_eq!(chars, vec![b'a', b'b']);
    // цвет ^2 применён, альфа от set_color сохранена
    assert_eq!(r.chars[0].3, Rgba::new(0, 255, 0, 255));

    // hideChar=1: второй символ не рисуется, но ширина учитывается
    let mut r2 = CountingRenderer::default();
    let n2 = draw_generic_string(
        &mut r2, &font, 0, 0, b"ab", color, false, 1, &table, &mut dec, utf,
    );
    assert_eq!(n2, 20);
    assert_eq!(r2.chars.len(), 1);
    assert_eq!(r2.chars[0].2, b'a');

    // невалидный шрифт — ноль вызовов
    let bad = ConsoleFont::default();
    let mut r3 = CountingRenderer::default();
    let n3 = draw_generic_string(
        &mut r3, &bad, 0, 0, b"ab", color, false, -1, &table, &mut dec, utf,
    );
    assert_eq!(n3, 0);
    assert!(r3.chars.is_empty());
}

#[test]
fn build_string_format() {
    assert_eq!(
        format_build_string(48, "1.0", 123, "abc", "linux", "x86_64", true),
        "Xash3D FWGS 48/1.0 build 123 abc-linux-x86_64"
    );
    assert_eq!(
        format_build_string(48, "1.0", 123, "abc", "linux", "x86_64", false),
        "v48/1.0 build 123 abc-linux-x86_64"
    );
}

// ---------- REALIZATION: нейтральные дефолты трейтов (без паник) ----------

struct BareRenderer;
impl Renderer for BareRenderer {}

struct BareLoader;
impl FontLoader for BareLoader {}

#[test]
fn realization_neutral_trait_defaults_do_not_panic() {
    let white = Rgba::new(255, 255, 255, 255);
    // голый impl Renderer: draw_character -> 0, фон/цвет — no-op
    let mut r = BareRenderer;
    assert_eq!(r.draw_character(1, 2, b'a', white), 0);
    r.draw_background(
        RectF { x: 0.0, y: 0.0, w: 10.0, h: 10.0 },
        true,
        128,
    );
    r.set_color(white);
    // сохранённый no-op рендерер — то же поведение
    let mut t = TodoRenderer;
    assert_eq!(t.draw_character(-5, 99, b'Z', white), 0);
    t.draw_background(RectF::default(), false, 0);
    t.set_color(white);
    // голый impl FontLoader: false, шрифт не тронут
    let mut loader = BareLoader;
    let mut font = ConsoleFont::default();
    let before = font;
    assert!(!loader.load_font(0, &mut font));
    assert_eq!(font, before);
    assert!(!font.is_valid());
}

#[test]
fn realization_load_conchars_with_neutral_loader_selects_size() {
    let mut c = make_console(40);
    c.load_conchars(&mut BareLoader, 800, -1);
    assert_eq!(c.cur_font_index, Some(1)); // select_font_size(-1, 800) == 1
    assert_eq!(c.last_used_font_index, Some(1));
    assert!(c.fonts.iter().all(|f| !f.valid)); // загрузчик ничего не загрузил
}

#[test]
fn realization_draw_paths_with_neutral_renderer_do_not_panic() {
    let mut c = make_console(40);
    c.fonts[1] = test_font();
    c.set_font(1);
    c.print_str("hello\nworld\n", 5.0);
    c.nprintf(0, "dbg", 10.0);
    let mut dec = UtfDecoder::default();
    let mut r = TodoRenderer;

    // геометрия строки считается по шрифту, а не по возврату рендерера
    let table = COLOR_TABLE_DEFAULT;
    let n = draw_generic_string(
        &mut r, &test_font(), 0, 0, b"^2ab", table[7], false, -1, &table,
        &mut dec, UtfContext::default(),
    );
    assert_eq!(n, 20);

    // solid-консоль: фон no-op, vislines выставлен настоящей логикой
    c.draw_solid_console(
        &mut r, &mut dec, 0.5, false, 640, 480, false, 1.0, true, false,
        KeyDest::Console, false, Some("build 1"),
    );
    assert_eq!(c.vislines, 240);

    c.draw_input(&mut r, &mut dec, KeyDest::Console, false);
    c.draw_notify(
        &mut r, &mut dec, 6.0, 3.0, true, false, KeyDest::Game, false,
    );
    assert!(c.draw_progress(&mut r, &mut dec, 50.0, 0.0, 640));
    assert_eq!(
        c.draw_debug_lines(&mut r, &mut dec, 11.0, KeyDest::Game, 640, 480, 800),
        1
    );
    c.draw_debug(
        &mut r, &mut dec, 11.0, KeyDest::Game, true, false, 640, 480, 800,
    );
}

// ---------- RUNTIME: реальный bitmap-шрифт (W3-B169/B138) + GL-квады (W3-B003) ----------

fn loaded_bitmap_font(index: usize) -> (BitmapMenuFontLoader, ConsoleFont) {
    let mut loader = BitmapMenuFontLoader::default();
    let mut font = ConsoleFont::default();
    assert!(loader.load_font(index, &mut font));
    (loader, font)
}

#[test]
fn runtime_bitmap_loader_loads_glyph_metrics() {
    // индекс 1 (дефолтный средний размер): tall=24 -> ширина 12, высота 24
    let (loader, font) = loaded_bitmap_font(1);
    assert!(font.is_valid());
    assert!(font.has_texture);
    assert_eq!(font.char_height(), 24);
    assert!(font.char_width(b'A') > 0);
    assert_eq!(font.char_width(b'A'), 12);
    assert_eq!(font.char_width(b' '), 12);
    assert_eq!(font.char_width(0xFF), 12);
    // BitmapFont из W3-B169 реально создан по встроенному BMP W3-B138
    assert_eq!(loader.backend.loaded_name.as_deref(), Some(MENU_FONT_TEXTURE_NAME));
    assert_eq!(loader.backend.loaded_len, 32_888);
    assert_eq!(loader.bitmap_font.image_width(), 256);
    assert_eq!(loader.bitmap_font.image_height(), 256);
    assert_eq!(loader.bitmap_font.h_image(), 1);
    // RGBA-лист декодирован (256*256*4), загружается при первом обращении
    let mut loader2 = BitmapMenuFontLoader::default();
    let rgba = loader2.decoded_rgba().expect("BMP листа декодируется");
    assert_eq!(rgba.len(), 256 * 256 * 4);
    assert!(rgba.iter().any(|&b| b != 0));
    // индекс 0/2 — свои tall
    let (_, f0) = loaded_bitmap_font(0);
    let (_, f2) = loaded_bitmap_font(2);
    assert_eq!((f0.char_width(b'A'), f0.char_height()), (8, 16));
    assert_eq!((f2.char_width(b'A'), f2.char_height()), (16, 32));
}

#[test]
fn runtime_bitmap_loader_failures_are_graceful() {
    let mut loader = BitmapMenuFontLoader::default();
    let mut font = ConsoleFont::default();
    let before = font;
    // индекс вне 0..3 — false, шрифт не тронут
    assert!(!loader.load_font(3, &mut font));
    assert_eq!(font, before);
    // нулевой tall — false
    let mut zero = BitmapMenuFontLoader::with_talls([0, 0, 0]);
    assert!(!zero.load_font(1, &mut font));
    assert_eq!(font, before);
    // load_conchars с реальным загрузчиком: шрифты валидны, выбор по ширине
    let mut c = make_console(40);
    c.load_conchars(&mut loader, 800, -1);
    assert!(c.fonts.iter().all(|f| f.valid));
    assert_eq!(c.cur_font_index, Some(1));
    assert_eq!(c.cur_font().expect("шрифт выбран").char_height(), 24);
    // upload без контекста не зовём; но плохая геометрия — 0 без паники и без GL
    assert_eq!(upload_menu_font_texture(&[], 0, 0), 0);
    assert_eq!(upload_menu_font_texture(&[0u8; 4], 2, 2), 0);
}

#[test]
fn runtime_gl_renderer_records_textured_quads() {
    let (_, font) = loaded_bitmap_font(1);
    let mut r = GlConsoleRenderer::new(w3_b003::RecordingGl::default(), font, 7);
    let white = Rgba::new(255, 255, 255, 255);

    // один символ: 1 квад = Begin + End + 4 TexCoord + 4 Vertex + 1 Color
    let adv = r.draw_character(0, 0, b'A', white);
    assert_eq!(adv, 12);
    assert_eq!(r.quads_drawn(), 1);
    let cmds = &r.gl().commands;
    assert!(cmds.contains(&w3_b003::GlCommand::Begin(w3_b003::GL_QUADS)));
    assert!(cmds.contains(&w3_b003::GlCommand::End));
    assert_eq!(
        cmds.iter().filter(|c| matches!(c, w3_b003::GlCommand::TexCoord2f(..))).count(),
        4
    );
    assert_eq!(
        cmds.iter().filter(|c| matches!(c, w3_b003::GlCommand::Vertex2f(..))).count(),
        4
    );
    // UV 'A' (0x41): col=1, row=4 -> u=1/16+hb, v=4/16+hb, размер 1/16-1/256
    let eps = 1e-6;
    let first_tc = cmds.iter().find_map(|c| match c {
        w3_b003::GlCommand::TexCoord2f(s, t) => Some((*s, *t)),
        _ => None,
    }).expect("есть TexCoord");
    assert!((first_tc.0 - (0.0625 + 0.5 / 256.0)).abs() < eps);
    assert!((first_tc.1 - (4.0 * 0.0625 + 0.5 / 256.0)).abs() < eps);
    // первая вершина — левый верхний угол клетки (0,0)
    let first_v = cmds.iter().find_map(|c| match c {
        w3_b003::GlCommand::Vertex2f(x, y) => Some((*x, *y)),
        _ => None,
    }).expect("есть Vertex");
    assert_eq!(first_v, (0.0, 0.0));

    // строка из 5 символов через draw_generic_string: advance по фонту, 5 квадов
    let mut dec = UtfDecoder::default();
    let table = COLOR_TABLE_DEFAULT;
    let before = r.quads_drawn();
    let font_copy = *r.font();
    let n = draw_generic_string(
        &mut r, &font_copy, 20, 40, b"Hello", table[7], false, -1, &table, &mut dec,
        UtfContext::default(),
    );
    assert_eq!(n, 5 * 12);
    assert_eq!(r.quads_drawn() - before, 5);

    // фон: квад + Disable/Enable(GL_TEXTURE)
    let bg_before = r.quads_drawn();
    r.draw_background(RectF { x: 0.0, y: 0.0, w: 100.0, h: 50.0 }, true, 128);
    assert_eq!(r.quads_drawn() - bg_before, 1);
    assert!(r.gl().commands.contains(&w3_b003::GlCommand::Disable(w3_b003::GL_TEXTURE)));
    assert!(r.gl().commands.contains(&w3_b003::GlCommand::Enable(w3_b003::GL_TEXTURE)));
}

#[test]
fn runtime_gl_renderer_headless_safety_and_solid_console() {
    let white = Rgba::new(255, 255, 255, 255);
    // невалидный шрифт: ни квада, advance 0, без паник
    let mut r = GlConsoleRenderer::new(
        w3_b003::RecordingGl::default(), ConsoleFont::default(), 7,
    );
    assert_eq!(r.draw_character(0, 0, b'A', white), 0);
    assert_eq!(r.quads_drawn(), 0);
    assert!(r.gl().commands.is_empty());
    // фон при заданной текстуре — настоящий квад даже без валидного шрифта
    r.draw_background(RectF { x: 0.0, y: 0.0, w: 10.0, h: 10.0 }, true, 128);
    assert_eq!(r.quads_drawn(), 1);
    r.set_color(white);
    assert!(r.gl().commands.iter().any(|c| matches!(c, w3_b003::GlCommand::Color4f(..))));
    // полностью не сконфигурированный (шрифт инвалиден И текстуры нет): всё no-op
    let mut r0 = GlConsoleRenderer::new(
        w3_b003::RecordingGl::default(), ConsoleFont::default(), 0,
    );
    r0.draw_background(RectF { x: 0.0, y: 0.0, w: 10.0, h: 10.0 }, true, 128);
    r0.set_color(white);
    assert_eq!(r0.quads_drawn(), 0);
    assert!(r0.gl().commands.is_empty());
    // валидный шрифт, но текстуры нет: advance по метрикам, квадов нет
    let (_, font) = loaded_bitmap_font(1);
    let mut r2 = GlConsoleRenderer::new(w3_b003::RecordingGl::default(), font, 0);
    assert_eq!(r2.draw_character(3, 5, b'B', white), 12);
    assert_eq!(r2.quads_drawn(), 0);
    assert!(r2.gl().commands.is_empty());

    // draw_solid_console через GL-рендерер: фон + строки консоли реально в GL-командах
    let mut c = make_console(40);
    c.fonts[1] = font;
    c.set_font(1);
    c.print_str("hello\nworld\n", 5.0);
    let mut dec = UtfDecoder::default();
    let mut gr = GlConsoleRenderer::new(w3_b003::RecordingGl::default(), font, 7);
    c.draw_solid_console(
        &mut gr, &mut dec, 0.5, false, 640, 480, false, 1.0, false, false,
        KeyDest::Console, false, None,
    );
    assert_eq!(c.vislines, 240);
    assert!(gr.quads_drawn() > 0);
    let begins = gr
        .gl()
        .commands
        .iter()
        .filter(|cmd| matches!(cmd, w3_b003::GlCommand::Begin(w3_b003::GL_QUADS)))
        .count();
    assert_eq!(begins as u64, gr.quads_drawn());
}
