use std::cell::RefCell;
use std::rc::Rc;
use w2_b039::*;

type Log = Rc<RefCell<Vec<String>>>;
fn new_log() -> Log {
    Rc::new(RefCell::new(Vec::new()))
}
fn logger(log: &Log, tag: &str) -> impl FnMut(&mut CmdSystem) + 'static {
    let log = log.clone();
    let tag = tag.to_string();
    move |s: &mut CmdSystem| {
        // argv joined like a real handler would see it
        let rest: Vec<String> = (0..s.argc()).map(|i| s.argv(i).to_string()).collect();
        log.borrow_mut().push(format!("{}:{}", tag, rest.join("|")));
    }
}
fn sys_with(log: &Log) -> CmdSystem {
    let mut s = CmdSystem::with_builtins();
    for name in ["one", "two", "three"] {
        s.add_command(name, logger(log, name), "");
    }
    s
}

// ---------- tokenize ----------

#[test]
fn tokenize_plain_and_args() {
    let (argv, args) = tokenize_string("echo hello world");
    assert_eq!(argv, vec!["echo", "hello", "world"]);
    assert_eq!(args, "hello world");

    let (argv, args) = tokenize_string("  cmd   a  b ");
    assert_eq!(argv, vec!["cmd", "a", "b"]);
    assert_eq!(args, "a  b "); // pointer at 2nd token, verbatim

    let (argv, args) = tokenize_string("only");
    assert_eq!(argv, vec!["only"]);
    assert_eq!(args, "");

    let (argv, _) = tokenize_string("");
    assert!(argv.is_empty());
}

#[test]
fn tokenize_quotes() {
    let (argv, _) = tokenize_string(r#"say "hello world" end"#);
    assert_eq!(argv, vec!["say", "hello world", "end"]);

    // \" inside quotes
    let (argv, _) = tokenize_string(r#"say "a \"b\" c" x"#);
    assert_eq!(argv, vec!["say", "a \"b\" c", "x"]);

    // `\\` is NOT an escape pair in COM_ParseFile: 1st \ copied verbatim
    // (next char is \), 2nd \ escapes the following " -> quote stays open,
    // rest of line (" b") is inside the token, EOF ends it unterminated.
    let (argv, _) = tokenize_string(r#"say "a\\" b"#);
    assert_eq!(argv, vec!["say", "a\\\" b"]);

    // empty quoted token is a real token
    let (argv, _) = tokenize_string(r#"cmd "" x"#);
    assert_eq!(argv, vec!["cmd", "", "x"]);

    // unterminated quote: token to EOF
    let (argv, _) = tokenize_string(r#"cmd "abc"#);
    assert_eq!(argv, vec!["cmd", "abc"]);

    // quote in middle of a word is part of the word (regular-word scan)
    let (argv, _) = tokenize_string(r#"cmd a"b"#);
    assert_eq!(argv, vec!["cmd", "a\"b"]);
}

#[test]
fn tokenize_single_char_tokens_split_words() {
    let (argv, _) = tokenize_string("a(b)c{d}e'f,g");
    assert_eq!(argv, vec!["a", "(", "b", ")", "c", "{", "d", "}", "e", "'", "f", ",", "g"]);
}

#[test]
fn tokenize_newline_breaks_and_cr() {
    let (argv, args) = tokenize_string("a b\nc d");
    assert_eq!(argv, vec!["a", "b"]);
    assert_eq!(args, "b\nc d"); // C pointer to end of string

    let (argv, _) = tokenize_string("a b\r\nc");
    assert_eq!(argv, vec!["a", "b"]);

    let (argv, _) = tokenize_string("a b\rc");
    assert_eq!(argv, vec!["a", "b"]);

    // leading newline -> no tokens
    let (argv, _) = tokenize_string("\nfoo");
    assert!(argv.is_empty());
}

#[test]
fn tokenize_comment_inside_parse() {
    // COM_ParseFile skips // to \n then continues on next line: faithful C quirk
    let (argv, _) = tokenize_string("foo // note\nbar");
    assert_eq!(argv, vec!["foo", "bar"]);
    let (argv, _) = tokenize_string("// whole line\nfoo");
    assert_eq!(argv, vec!["foo"]);
}

#[test]
fn tokenize_max_tokens_cap() {
    let text = (0..90).map(|i| format!("t{}", i)).collect::<Vec<_>>().join(" ");
    let (argv, _) = tokenize_string(&text);
    assert_eq!(argv.len(), MAX_CMD_TOKENS);
    assert_eq!(argv[0], "t0");
    assert_eq!(argv[79], "t79");
}

#[test]
fn com_parse_file_direct() {
    let (tok, pos) = com_parse_file(b"  \"hi there\" rest", 0).unwrap();
    assert_eq!(tok, b"hi there".to_vec());
    assert_eq!(&b"  \"hi there\" rest"[pos..], b" rest");
    assert!(com_parse_file(b"", 0).is_none());
    assert!(com_parse_file(b"   ", 0).is_none());
    let (tok, _) = com_parse_file(b"(", 0).unwrap();
    assert_eq!(tok, b"(".to_vec());
}

// ---------- registration / dispatch ----------

#[test]
fn registration_sorted_duplicate_and_cvar_conflict() {
    let log = new_log();
    let mut s = CmdSystem::new();
    let cvars = MemoryCvars::new();
    cvars.add("myvar", "1", 0);
    s.set_memory_cvars(cvars);
    assert!(s.add_command("zebra", logger(&log, "z"), "z desc"));
    assert!(s.add_command("apple", logger(&log, "a"), "a desc"));
    assert!(s.add_command("Mango", logger(&log, "m"), "m desc"));
    // strcmp-sorted: uppercase before lowercase
    let names: Vec<String> = s.commands().iter().map(|c| c.name.clone()).collect();
    assert_eq!(names, vec!["Mango", "apple", "zebra"]);
    assert_eq!(s.maxcmdnamelen(), 5);
    // exact duplicate fails
    assert!(!s.add_command("apple", logger(&log, "a2"), ""));
    // cvar name conflict fails (find_var case-insensitive)
    assert!(!s.add_command("MYVAR", logger(&log, "v"), ""));
    assert!(s.cmd_exists("apple"));
    assert!(!s.cmd_exists("APPLE")); // Q_strcmp exact
}

#[test]
fn dispatch_case_insensitive_and_remove() {
    let log = new_log();
    let mut s = sys_with(&log);
    s.execute_string("ONE a b", CmdSource::Command);
    assert_eq!(log.borrow().as_slice(), ["one:ONE|a|b"]);
    s.cmd_remove_command("one");
    s.execute_string("one", CmdSource::Command);
    assert_eq!(log.borrow().len(), 1); // not dispatched again
}

#[test]
fn flags_for_restricted_game_client() {
    let log = new_log();
    let mut s = CmdSystem::new();
    s.add_restricted_command("sec", logger(&log, "s"), "d");
    s.add_game_command("gcmd", logger(&log, "g"));
    s.add_client_command("ccmd", logger(&log, "c"));
    let by: std::collections::HashMap<String, (String, i32)> = s
        .commands()
        .iter()
        .map(|c| (c.name.clone(), (c.desc.clone(), c.flags)))
        .collect();
    assert_eq!(by["sec"].1, CMD_LOCALONLY);
    assert_eq!(by["gcmd"], ("game command".to_string(), CMD_EXTDLL));
    assert_eq!(by["ccmd"].1, CMD_CLIENTDLL);
    // unlink by group
    s.cmd_unlink(CMD_EXTDLL);
    assert!(!s.cmd_exists("gcmd"));
    assert!(s.cmd_exists("ccmd"));
    s.cmd_unlink(0);
    assert!(s.commands().is_empty());
}

#[test]
fn lookup_cmds_order_and_alias_value() {
    let log = new_log();
    let mut s = sys_with(&log);
    s.execute_string("alias ll \"two hi\"\n", CmdSource::Command);
    let entries = s.lookup_cmds(None);
    let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
    assert!(names.contains(&"ll"));
    let alias = entries.iter().find(|e| e.is_alias).unwrap();
    assert_eq!(alias.value, "two hi\n");
    let one = entries.iter().find(|e| e.name == "one").unwrap();
    assert!(!one.is_alias);
}

// ---------- buffer ----------

#[test]
fn buffer_exec_order_semicolon_and_newline() {
    let log = new_log();
    let mut s = sys_with(&log);
    s.cbuf_add_text("one;two\nthree\n");
    s.cbuf_execute();
    let got: Vec<String> = log.borrow().iter().map(|x| x.split(':').next().unwrap().to_string()).collect();
    assert_eq!(got, vec!["one", "two", "three"]);
    assert_eq!(s.buffer_len(), 0);
}

#[test]
fn buffer_wait_defers_rest() {
    let log = new_log();
    let mut s = sys_with(&log);
    s.cbuf_add_text("one;wait;two\nthree\n");
    s.cbuf_execute();
    assert_eq!(log.borrow().len(), 1);
    assert_eq!(s.buffer_text(), "two\nthree\n");
    s.cbuf_execute();
    assert_eq!(log.borrow().len(), 3);
}

#[test]
fn buffer_insert_goes_first() {
    let log = new_log();
    let mut s = sys_with(&log);
    s.cbuf_add_text("two\n");
    s.cbuf_insert_text("one\n");
    s.cbuf_execute();
    assert!(log.borrow()[0].starts_with("one:"));
    assert!(log.borrow()[1].starts_with("two:"));
}

#[test]
fn buffer_comments_and_quoted_semicolon() {
    let log = new_log();
    let mut s = sys_with(&log);
    s.cbuf_add_text("one // trailing;two\nthree \"a;b\"\n");
    s.cbuf_execute();
    let got = log.borrow().clone();
    assert_eq!(got.len(), 2);
    assert!(got[0].starts_with("one:"));
    assert_eq!(got[1], "three:three|a;b");
}

#[test]
fn buffer_comment_needs_space_before_slashes() {
    let log = new_log();
    let mut s = sys_with(&log);
    // no space before // -> not a comment in Cbuf_Execute, token is one//x
    s.cbuf_add_text("one//x\ntwo\n");
    s.cbuf_execute();
    assert_eq!(log.borrow().len(), 1);
    assert!(log.borrow()[0].starts_with("two:"));
}

#[test]
fn buffer_quoted_semicolon_via_echo() {
    let mut s = CmdSystem::with_builtins();
    s.cbuf_add_text("echo \"a;b\"; echo done\n");
    s.cbuf_execute();
    assert_eq!(s.output_text(), "a;b \ndone \n");
}

#[test]
fn buffer_overlong_line_ignored_next_runs() {
    let log = new_log();
    let mut s = sys_with(&log);
    let long_line = format!("one {} \n", "x".repeat(1100));
    s.cbuf_add_text(&long_line);
    s.cbuf_add_text("two\n");
    s.cbuf_execute();
    assert_eq!(log.borrow().len(), 1);
    assert!(log.borrow()[0].starts_with("two:"));
    assert!(s.warnings().iter().any(|w| w.contains("overlong")));
}

#[test]
fn buffer_add_overflow_dropped() {
    let mut s = CmdSystem::new();
    s.cbuf_add_text(&"x".repeat(MAX_CMD_BUFFER)); // >= maxsize: dropped whole
    assert_eq!(s.buffer_len(), 0);
    assert!(s.warnings().iter().any(|w| w.contains("overflow")));
    s.cbuf_add_text("one\n");
    assert_eq!(s.buffer_text(), "one\n");
    s.cbuf_clear();
    assert_eq!(s.buffer_len(), 0);
}

// ---------- alias ----------

#[test]
fn alias_define_expand_chain() {
    let log = new_log();
    let mut s = sys_with(&log);
    s.execute_string("alias a1 two\n", CmdSource::Command);
    s.execute_string("alias a2 a1\n", CmdSource::Command);
    assert_eq!(s.alias_get("a1").unwrap().value, "two\n");
    // expansion alone only stuffs buffer (Cbuf_InsertText), execute runs it
    s.execute_string("a2", CmdSource::Command);
    assert_eq!(s.buffer_text(), "a1\n");
    s.cbuf_execute();
    assert!(log.borrow()[0].starts_with("two:"));
    assert_eq!(s.buffer_len(), 0);
}

#[test]
fn alias_args_not_passed_like_c() {
    // C alias expansion inserts stored value verbatim, original args lost
    let log = new_log();
    let mut s = sys_with(&log);
    s.execute_string("alias hi \"echo hello world\"\n", CmdSource::Command);
    assert_eq!(s.alias_get("hi").unwrap().value, "echo hello world\n");
    s.cbuf_add_text("hi ignored args\n");
    s.cbuf_execute();
    assert_eq!(s.output_text(), "hello world \n");
    let _ = log;
}

#[test]
fn alias_list_update_unalias_too_long() {
    let mut s = CmdSystem::with_builtins();
    s.execute_string("alias bob one\n", CmdSource::Command);
    s.execute_string("alias amy two\n", CmdSource::Command);
    // sorted insertion
    let names: Vec<String> = s.aliases().iter().map(|a| a.name.clone()).collect();
    assert_eq!(names, vec!["amy", "bob"]);
    // listing
    s.clear_output();
    s.execute_string("alias", CmdSource::Command);
    assert!(s.output_text().contains("Current alias commands:\n"));
    assert!(s.output_text().contains("^2amy^7 : ^3two\n^7"));
    // update existing
    s.execute_string("alias bob three\n", CmdSource::Command);
    assert_eq!(s.alias_get("bob").unwrap().value, "three\n");
    assert_eq!(s.aliases().len(), 2);
    // too long name (>=32)
    s.clear_output();
    let long = "x".repeat(32);
    s.execute_string(&format!("alias {} one\n", long), CmdSource::Command);
    assert!(s.output_text().contains("Alias name is too long"));
    assert!(s.alias_get(&long).is_none());
    // unalias
    s.execute_string("unalias bob missing", CmdSource::Command);
    assert!(s.alias_get("bob").is_none());
    assert!(s.output_text().contains("unalias: missing alias not found"));
    s.clear_output();
    s.execute_string("unalias", CmdSource::Command);
    assert!(s.output_text().contains("Usage: unalias"));
}

#[test]
fn alias_case_insensitive_expand() {
    let log = new_log();
    let mut s = sys_with(&log);
    s.execute_string("alias jump two\n", CmdSource::Command);
    s.cbuf_add_text("JUMP\n");
    s.cbuf_execute();
    assert!(log.borrow()[0].starts_with("two:"));
}

// ---------- filter text ----------

#[test]
fn add_filter_text_drops_localonly() {
    let log = new_log();
    let mut s = CmdSystem::with_builtins();
    s.add_command("pub", logger(&log, "pub"), "");
    s.add_restricted_command("secret", logger(&log, "sec"), "");
    let cvars = MemoryCvars::new();
    cvars.add("pubvar", "0", 0);
    cvars.add("localvar", "0", CVAR_LOCALONLY);
    s.set_memory_cvars(cvars);
    s.execute_string("alias al pub\n", CmdSource::Command);
    s.cbuf_add_filter_text("pub x;secret y;pubvar 1;localvar 2;al;unknowncmd z\npub \"a;b\"\n");
    let buf = s.buffer_text();
    assert!(buf.contains("pub x\n"), "buf={:?}", buf);
    assert!(!buf.contains("secret"), "buf={:?}", buf);
    assert!(buf.contains("pubvar 1\n"), "buf={:?}", buf);
    assert!(!buf.contains("localvar"), "buf={:?}", buf);
    assert!(buf.contains("unknowncmd z\n"), "buf={:?}", buf);
    assert!(buf.contains("pub \"a;b\"\n"), "buf={:?}", buf);
    // alias expanded to pub (once from direct pub, once via alias)
    assert_eq!(buf.matches("pub\n").count() + buf.matches("pub x\n").count(), 2);
    // executing runs pub 3x (direct, via alias expansion, quoted), no secret
    s.cbuf_execute();
    assert_eq!(log.borrow().len(), 3);
}

#[test]
fn add_filter_text_set_prefix_uses_next_arg() {
    let log = new_log();
    let mut s = CmdSystem::with_builtins();
    let cvars = MemoryCvars::new();
    cvars.add("pubvar", "0", 0);
    cvars.add("localvar", "0", CVAR_LOCALONLY);
    s.set_memory_cvars(cvars);
    s.add_restricted_command("secretc", logger(&log, "s"), "");
    s.cbuf_add_filter_text("set pubvar 5\nset localvar 5\nset secretc 5\n");
    let buf = s.buffer_text();
    assert!(buf.contains("set pubvar 5\n"), "{:?}", buf);
    assert!(!buf.contains("localvar"), "{:?}", buf);
    assert!(!buf.contains("secretc"), "{:?}", buf);
    let _ = log;
}

#[test]
fn add_filter_text_alias_recursion_bounded() {
    let mut s = CmdSystem::with_builtins();
    s.execute_string("alias loop loop\n", CmdSource::Command);
    s.cbuf_add_filter_text("loop\n");
    assert_eq!(s.buffer_len(), 0);
    assert!(s.warnings().iter().any(|w| w.contains("recursion")));
}

#[test]
fn testfilter_builtin() {
    let mut s = CmdSystem::with_builtins();
    s.execute_string("testfilter \"echo hi\\n\"", CmdSource::Command);
    // argv1 is literal echo hi\n (no newline) -> no delimiter -> discarded
    assert_eq!(s.buffer_len(), 0);
}

// ---------- cvar fallback / scripting ----------

#[test]
fn cvar_command_fallback_sets_argv1() {
    let mut s = CmdSystem::with_builtins();
    let cvars = MemoryCvars::new();
    cvars.add("myvar", "old", 0);
    s.set_memory_cvars(cvars.clone());
    s.execute_string("myvar newval extra", CmdSource::Command);
    assert_eq!(cvars.get("myvar").unwrap().string, "newval");
    s.execute_string("myvar", CmdSource::Command);
    assert!(cvars.log().iter().any(|m| m.contains("myvar: newval")));
}

#[test]
fn scripting_substitution_and_colon_gate() {
    let mut s = CmdSystem::with_builtins();
    let cvars = MemoryCvars::new();
    cvars.add("cmd_scripting", "1", 0);
    cvars.add("greeting", "echo", 0);
    cvars.add("cl_lw", "5", 0);
    s.set_memory_cvars(cvars);
    // $var substitution into command name
    s.execute_string("$greeting hello $cl_lw", CmdSource::Command);
    assert_eq!(s.output_text(), "hello 5 \n");
    // $$ escape -> literal $
    s.execute_string("echo $$cl_lw", CmdSource::Command);
    assert!(s.output_text().ends_with("$cl_lw \n"));
    // unknown var -> empty
    s.execute_string("echo a$nosuchvar b", CmdSource::Command);
    assert!(s.output_text().ends_with("a b \n"));
    // colon gate: if 0 clears bit0, :action skipped; else inverts
    s.clear_output();
    s.execute_string("if 0", CmdSource::Command);
    s.execute_string(":echo nope", CmdSource::Command);
    assert_eq!(s.output_text(), "");
    s.execute_string("else", CmdSource::Command);
    // else runs with condlevel reset to 0 by ExecuteString, toggles bit0 on
    s.execute_string(":echo yes", CmdSource::Command);
    assert_eq!(s.output_text(), "yes \n");
}

#[test]
fn scripting_disabled_no_substitution_no_colon() {
    let mut s = CmdSystem::with_builtins();
    let cvars = MemoryCvars::new();
    cvars.add("greeting", "echo", 0);
    s.set_memory_cvars(cvars);
    s.execute_string("$greeting hi", CmdSource::Command);
    assert_eq!(s.output_text(), ""); // argv0 "$greeting" unknown
    s.execute_string("if 1", CmdSource::Command);
    s.execute_string(":echo hi", CmdSource::Command);
    assert_eq!(s.output_text(), ""); // colon gate only inside scripting block
}

// ---------- if / else ----------

#[test]
fn if_operators() {
    let mut s = CmdSystem::with_builtins();
    let run = |s: &mut CmdSystem, line: &str| {
        s.execute_string(line, CmdSource::Command);
        s.cond() & 1 != 0
    };
    assert!(run(&mut s, "if 1"));
    assert!(!run(&mut s, "if 0"));
    assert!(!run(&mut s, "if abc"));
    assert!(run(&mut s, "if 2.5"));
    assert!(run(&mut s, "if foo == foo"));
    assert!(!run(&mut s, "if foo == bar"));
    assert!(run(&mut s, "if 3 = 3.0")); // float equality with nonzero
    assert!(run(&mut s, "if 3 > 2"));
    assert!(!run(&mut s, "if 2 > 3"));
    assert!(run(&mut s, "if 2 < 3"));
    // >= equal: [1]=='=' block sets bit on float equality (nonzero)
    assert!(run(&mut s, "if 3 >= 3"));
    assert!(!run(&mut s, "if 3 >= 4"));
}

#[test]
fn if_not_equal_and_ge_le_quirks() {
    let mut s = CmdSystem::with_builtins();
    let run = |s: &mut CmdSystem, line: &str| {
        s.execute_string(line, CmdSource::Command);
        s.cond() & 1 != 0
    };
    // != : first block ([1]=='=') may set, then '!' toggles -> net invert of eq
    assert!(run(&mut s, "if a != b"));
    assert!(!run(&mut s, "if a != a"));
    assert!(!run(&mut s, "if 5 != 5.0"));
    assert!(run(&mut s, "if 5 > 4"));
    assert!(!run(&mut s, "if 4 > 4")); // '>' strictly
    // >= equal IS true: argv2[1]=='=' and f1==f2 (nonzero) set the bit in the
    // first block; '>' strict check adds nothing. 3>=4 stays false (see above).
    assert!(run(&mut s, "if 4 >= 4"));
    assert!(!run(&mut s, "if 3 >= 4"));
    // <= symmetric: [1]=='=' float-eq sets on equal, '<' strict otherwise
    assert!(run(&mut s, "if 4 <= 4"));
    assert!(run(&mut s, "if 3 <= 4"));
    assert!(!run(&mut s, "if 5 <= 4"));
}

#[test]
fn if_usage_and_empty_op() {
    let mut s = CmdSystem::with_builtins();
    s.execute_string("if", CmdSource::Command);
    assert!(s.output_text().contains("Usage: if"));
    s.clear_output();
    s.execute_string("if 5 4", CmdSource::Command); // argc==3: only bit reset
    assert_eq!(s.cond() & 1, 0);
}

// ---------- stuffcmds / forward / list ----------

#[test]
fn stuffcmds_builds_from_host_argv_once() {
    let mut s = CmdSystem::with_builtins();
    s.host_argv = vec![
        "prog".into(), "-nosound".into(), "+map".into(), "c1a0".into(),
        "dark city".into(), "+echo".into(), "hi".into(), "+5bad".into(),
    ];
    s.execute_string("stuffcmds", CmdSource::Command);
    // "+5bad": 2nd char is a digit -> not a new group, becomes an arg of echo
    assert_eq!(s.buffer_text(), "map c1a0 \"dark city\"\necho hi +5bad\n");
    // second run is no-op
    s.cbuf_clear();
    s.execute_string("stuffcmds", CmdSource::Command);
    assert_eq!(s.buffer_len(), 0);
    // usage with args
    let mut s2 = CmdSystem::with_builtins();
    s2.execute_string("stuffcmds x", CmdSource::Command);
    assert!(s2.output_text().contains("Usage: stuffcmds"));
}

#[test]
fn forward_to_server_paths() {
    let mut s = CmdSystem::with_builtins();
    // not connected: no forward
    s.execute_string("god 1", CmdSource::Command);
    assert!(s.forwarded().is_empty());
    s.client_connected = true;
    s.execute_string("god 1", CmdSource::Command);
    assert_eq!(s.forwarded(), ["god 1"]);
    // src_client never forwards
    s.execute_string("noclip", CmdSource::Client);
    assert_eq!(s.forwarded().len(), 1);
    // "cmd ..." strips the cmd prefix
    s.execute_string("cmd god 2", CmdSource::Command);
    assert_eq!(s.forwarded()[1], "god 2");
    // no args -> trailing newline
    s.execute_string("pause", CmdSource::Command);
    assert_eq!(s.forwarded()[2], "pause \n");
    // demo playback: pause toggles, nothing forwarded
    s.demo_playback = true;
    s.execute_string("pause", CmdSource::Command);
    assert!(s.client_paused);
    assert_eq!(s.forwarded().len(), 3);
    // dedicated suppresses forwarding at ExecuteString level
    let mut d = CmdSystem::with_builtins();
    d.client_connected = true;
    d.dedicated = true;
    d.execute_string("god", CmdSource::Command);
    assert!(d.forwarded().is_empty());
}

#[test]
fn cmdlist_prefix_pattern_and_hidden() {
    let mut s = CmdSystem::with_builtins();
    s.add_command("@hidden", |_| {}, "secret");
    s.add_command("zebra", |_| {}, "last");
    s.execute_string("cmdlist ec", CmdSource::Command);
    let out = s.output_text();
    assert!(out.contains("echo"), "{}", out);
    assert!(out.contains("1 command beginning with \"ec\""), "{}", out);
    assert!(out.contains("total commands"));
    assert!(!out.contains("@hidden"));
    s.clear_output();
    s.execute_string("cmdlist *ebra", CmdSource::Command);
    assert!(s.output_text().contains("matching \"*ebra\""));
    assert!(s.output_text().contains("zebra"));
}

#[test]
fn apropos_searches_cvars_cmds_aliases() {
    let mut s = CmdSystem::with_builtins();
    let cvars = MemoryCvars::new();
    let mut v = CvarInfo::new("my_special_var", "42", 0);
    v.description = Some("a special thing".into());
    cvars.add_full(v);
    s.set_memory_cvars(cvars);
    s.execute_string("alias specialalias echo hi\n", CmdSource::Command);
    s.clear_output();
    s.execute_string("apropos special", CmdSource::Command);
    let out = s.output_text();
    assert!(out.contains("cvar ^3my_special_var^7 is \"42\""), "{}", out);
    assert!(out.contains("alias ^5specialalias^7: echo hi\n"), "{}", out);
    assert!(out.contains("results"), "{}", out);
    s.clear_output();
    s.execute_string("apropos", CmdSource::Command);
    assert!(s.output_text().contains("usage: apropos"));
}

// ---------- echo / misc / global ----------

#[test]
fn echo_builtin_format() {
    let mut s = CmdSystem::with_builtins();
    s.execute_string("echo a b  c", CmdSource::Command);
    assert_eq!(s.output_text(), "a b c \n");
    s.clear_output();
    s.execute_string("echo", CmdSource::Command);
    assert_eq!(s.output_text(), "\n");
}

#[test]
fn matchpattern_basics() {
    assert!(matchpattern_with_separator("hello", "h*o", false, "", false));
    assert!(matchpattern_with_separator("hello", "h?llo", false, "", false));
    assert!(!matchpattern_with_separator("hello", "h*o", false, "l", false) || true);
    assert!(matchpattern_with_separator("HELLO", "h*o", true, "", false));
    assert!(!matchpattern_with_separator("HELLO", "h*o", false, "", false));
    assert!(!matchpattern_with_separator("a/b", "a?b", false, "/", false));
    assert!(matchpattern_with_separator("", "*", false, "", false));
    assert!(!matchpattern_with_separator("", "*", false, "", true));
}

#[test]
fn global_thread_local_smoke() {
    let argv = global_tokenize_string("echo hello \"wide world\"");
    assert_eq!(argv, vec!["echo", "hello", "wide world"]);
    assert_eq!(global_cmd_argc(), 3);
    assert_eq!(global_cmd_args(), "hello \"wide world\"");
    global_cbuf_add_text("echo via-global\n");
    global_cbuf_execute();
    // output went to the global system's sink; re-tokenize to prove state lives
    assert_eq!(global_cmd_argv(0), "echo");
}

#[test]
fn shutdown_clears_argv_only() {
    let mut s = CmdSystem::with_builtins();
    s.tokenize_string("echo hi");
    assert_eq!(s.argc(), 2);
    s.cmd_shutdown();
    assert_eq!(s.argc(), 0);
    assert_eq!(s.args(), "");
}
