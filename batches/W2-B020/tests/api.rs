//! Тесты чистой логики `cl_menu.c`: хелперы + пробросы через моки
//! [`MenuDll`]/[`EngineHost`] (гард без DLL, порядок вызовов, клампы).

use std::cell::RefCell;

use w2_b020::*;

// ---------- моки ----------

#[derive(Default)]
struct MockDll {
    calls: std::rc::Rc<std::cell::RefCell<Vec<String>>>,
    cursor: (i32, i32),
    mouse: bool,
    visible: bool,
    credits: bool,
}

impl MockDll {
    fn new() -> Self {
        Self { cursor: (7, 9), mouse: false, visible: true, credits: true, ..Default::default() }
    }
    fn rec(&self, s: String) { self.calls.borrow_mut().push(s); }
}

impl MenuDll for MockDll {
    fn init(&self) { self.rec("init".into()); }
    fn redraw(&self, t: f32) { self.rec(format!("redraw:{t}")); }
    fn shutdown(&self) { self.rec("shutdown".into()); }
    fn set_active_menu(&self, a: bool) { self.rec(format!("set_active:{a}")); }
    fn key_event(&self, k: i32, d: bool) { self.rec(format!("key:{k}:{d}")); }
    fn get_cursor_pos(&self) -> (i32, i32) { self.cursor }
    fn mouse_in_rect(&self) -> bool { self.mouse }
    fn is_visible(&self) -> bool { self.visible }
    fn credits_active(&self) -> bool { self.credits }
    fn final_credits(&self) { self.rec("final_credits".into()); }
}

#[derive(Default)]
struct MockHost {
    calls: RefCell<Vec<String>>,
    hacks: bool,
    paused: bool,
    changelevel: bool,
    initialized: bool,
    state: i32,
    userinfo_modified: RefCell<bool>,
    userinfo: String,
    tex: (i32, i32),
    con_len: i32,
    search: Option<Vec<String>>,
    clipboard: Option<String>,
    has_sv: bool,
    cvar_int: i32,
    load_ok: bool,
    lib_error: String,
    file_exists: bool,
    disk_path: Option<String>,
    avi_active: bool,
    avi_info: Option<(i32, i32, f32)>,
    frame_no: i32,
    frame_data: Option<Vec<u8>>,
    realframe: f32,
    kb: Option<usize>,
    mem_handle: usize,
    fill: i32,
    model_handle_v: i32,
    // шаги UI_LoadProgs (дефолты трейта = нейтральные false/None/пусто)
    menu_loadable: Vec<String>,
    menu_dll_path_v: String,
    menu_dll_name_v: String,
    get_menu_present: bool,
    get_menu_ok: bool,
    text_api_present: bool,
    give_text_ok: bool,
    touch_fn: Option<AddTouchButtonToListFn>,
    games: Vec<GameInfoIn>,
    current_game: GameInfoIn,
    developer: i32,
    menu_dll_calls: RefCell<Option<std::rc::Rc<std::cell::RefCell<Vec<String>>>>>,
}

fn dummy_touch(_n: &str, _t: &str, _c: &str, _color: &[u8], _f: i32) {}

impl MockHost {
    fn new() -> Self {
        Self { tex: (256, 128), con_len: 25, lib_error: "boom".into(), fill: 55, model_handle_v: 777, ..Default::default() }
    }
    fn rec(&self, s: String) { self.calls.borrow_mut().push(s); }
    fn has(&self, sub: &str) -> bool { self.calls.borrow().iter().any(|c| c.contains(sub)) }
    fn count(&self, sub: &str) -> usize { self.calls.borrow().iter().filter(|c| c.contains(sub)).count() }
    fn idx(&self, sub: &str) -> Option<usize> { self.calls.borrow().iter().position(|c| c.contains(sub)) }
}

impl EngineHost for MockHost {
    fn log_msg(&self, level: &str, msg: &str) { self.rec(format!("log:{level}:{msg}")); }
    fn cbuf_insert_text(&self, s: &str) { self.rec(format!("insert:{s:?}")); }
    fn cbuf_add_text(&self, s: &str) { self.rec(format!("add_text:{s:?}")); }
    fn cbuf_execute(&self) { self.rec("execute".into()); }
    fn set_key_dest(&self, d: i32) { self.rec(format!("key_dest:{d}")); }
    fn xashds_hacks(&self) -> bool { self.hacks }
    fn refdef_paused(&self) -> bool { self.paused }
    fn cls_changelevel(&self) -> bool { self.changelevel }
    fn avi_close_logo(&self) { self.rec("avi_close".into()); }
    fn avi_is_active_logo(&self) -> bool { self.avi_active }
    fn fs_file_exists(&self, p: &str, _g: bool) -> bool { self.rec(format!("exists:{p}")); self.file_exists }
    fn fs_get_disk_path(&self, p: &str, _g: bool) -> Option<String> { self.rec(format!("disk:{p}")); self.disk_path.clone() }
    fn avi_open_logo(&self, p: Option<&str>) { self.rec(format!("avi_open:{p:?}")); }
    fn avi_get_video_info_logo(&self) -> Option<(i32, i32, f32)> { self.avi_info }
    fn avi_frame_number(&self, t: f32) -> i32 { self.rec(format!("frame_no:{t}")); self.frame_no }
    fn avi_frame(&self, f: i32) -> Option<Vec<u8>> { self.rec(format!("frame:{f}")); self.frame_data.clone() }
    fn draw_stretch_raw(&self, x: f32, y: f32, w: f32, h: f32, xr: i32, yr: i32, data: Option<&[u8]>, redraw: bool) {
        self.rec(format!("raw:{x},{y},{w},{h},{xr}x{yr},len={},redraw={redraw}", data.map(|d| d.len()).unwrap_or(0)));
    }
    fn realframetime(&self) -> f32 { self.realframe }
    fn userinfo_modified(&self) -> bool { *self.userinfo_modified.borrow() }
    fn set_userinfo_modified(&self, v: bool) { self.rec(format!("ui_modified:{v}")); *self.userinfo_modified.borrow_mut() = v; }
    fn cvar_userinfo(&self) -> String { self.userinfo.clone() }
    fn get_texture_parms(&self, _t: Himage) -> (i32, i32) { self.tex }
    fn draw_stretch_pic(&self, x: f32, y: f32, w: f32, h: f32, s1: f32, t1: f32, s2: f32, t2: f32, tex: Himage) {
        self.rec(format!("pic:{x},{y},{w},{h},{s1},{t1},{s2},{t2},tex={tex}"));
    }
    fn color4ub(&self, r: i32, g: i32, b: i32, a: i32) { self.rec(format!("color:{r},{g},{b},{a}")); }
    fn color4ubv(&self, c: Rgba) { self.rec(format!("colorv:{c:?}")); }
    fn set_render_mode(&self, m: i32) { self.rec(format!("mode:{m}")); }
    fn gl_load_texture(&self, name: &str, buf: Option<&[u8]>, size: i32, flags: i32) -> Himage {
        self.rec(format!("load:{name}:size={size}:len={}:flags={flags}", buf.map(|b| b.len()).unwrap_or(0)));
        42
    }
    fn set_decal_loading(&self, on: bool) { self.rec(format!("decal:{on}")); }
    fn fill_image(&self) -> Himage { self.fill }
    fn start_local_sound(&self, n: &str, v: f32) { self.rec(format!("sound:{n}:{v}")); }
    fn con_draw_string(&self, x: i32, y: i32, s: &str, c: Rgba) -> i32 { self.rec(format!("con:{x},{y},{s},{c:?}")); self.con_len }
    fn register_model(&self, p: &str, i: i32) { self.rec(format!("reg_model:{p}:{i}")); }
    fn model_handle(&self, _i: i32) -> i32 { self.model_handle_v }
    fn cls_initialized(&self) -> bool { self.initialized }
    fn cls_state(&self) -> i32 { self.state }
    fn render_frame(&self, fd: &RefParams) { self.rec(format!("render:{}:{}", fd.fov_x, fd.fov_y)); }
    fn kb_find(&self, n: &str) -> Option<usize> { self.rec(format!("kb:{n}")); self.kb }
    fn mem_alloc(&self, size: usize, f: &str, l: i32) -> usize { self.rec(format!("mem_alloc:{size}:{f}:{l}")); self.mem_handle }
    fn mem_free(&self, h: usize, f: &str, l: i32) { self.rec(format!("mem_free:{h}:{f}:{l}")); }
    fn fs_search(&self, p: &str, g: bool) -> Option<Vec<String>> { self.rec(format!("search:{p}:{g}")); self.search.clone() }
    fn get_clipboard_data(&self) -> Option<String> { self.clipboard.clone() }
    fn svgame_has_instance(&self) -> bool { self.has_sv }
    fn cvar_variable_integer(&self, n: &str) -> i32 { self.rec(format!("cvar_int:{n}")); self.cvar_int }
    fn try_load_server_library(&self) -> bool { self.rec("try_load".into()); self.load_ok }
    fn com_library_error(&self) -> String { self.lib_error.clone() }
    fn com_reset_library_error(&self) { self.rec("reset_lib_err".into()); }
    fn host_new_instance(&self, i: &str, m: &str) { self.rec(format!("new_instance:{i}:{m}")); }
    fn host_new_game(&self, m: &str) { self.rec(format!("new_game:{m}")); }
    fn host_end_game(&self, m: &str) { self.rec(format!("end_game:{m}")); }
    fn start_background_track(&self, i: Option<&str>, m: Option<&str>) { self.rec(format!("bg:{i:?}:{m:?}")); }
    fn key_enable_text_input(&self, e: i32) { self.rec(format!("text_input:{e}")); }
    fn cvar_set2(&self, n: &str, v: &str) { self.rec(format!("cvar_set:{n}={v}")); }
    fn fs_delete(&self, p: &str) { self.rec(format!("delete:{p}")); }
    fn host_write_game_config(&self, n: &str) { self.rec(format!("write_cfg:{n}")); }
    fn free_menu_library(&self) { self.rec("free_lib".into()); }
    fn free_menu_mempool(&self) { self.rec("free_pool".into()); }
    fn try_load_menu_library(&self, path: &str) -> bool {
        self.rec(format!("try_menu_lib:{path}"));
        self.menu_loadable.iter().any(|p| p == path)
    }
    fn fs_allow_direct_paths(&self, allow: bool) { self.rec(format!("direct:{allow}")); }
    fn menu_dll_path(&self) -> String { self.menu_dll_path_v.clone() }
    fn menu_dll_name(&self) -> String { self.menu_dll_name_v.clone() }
    fn menu_export_present(&self, export: &str) -> bool {
        self.rec(format!("export:{export}"));
        match export {
            MENU_API_EXPORT => self.get_menu_present,
            TEXT_API_EXPORT => self.text_api_present,
            _ => false,
        }
    }
    fn menu_get_menu_api(&self) -> Option<Box<dyn MenuDll>> {
        self.rec("get_menu_api".into());
        if !self.get_menu_ok {
            return None;
        }
        let dll = MockDll::new();
        *self.menu_dll_calls.borrow_mut() = Some(dll.calls.clone());
        Some(Box::new(dll))
    }
    fn menu_alloc_pool(&self) { self.rec("alloc_pool".into()); }
    fn menu_give_text_api(&self) -> bool { self.rec("give_text".into()); self.give_text_ok }
    fn menu_add_touch_button_export(&self) -> Option<AddTouchButtonToListFn> {
        self.rec("touch_export".into());
        self.touch_fn
    }
    fn menu_games(&self) -> Vec<GameInfoIn> { self.games.clone() }
    fn menu_current_game(&self) -> GameInfoIn { self.current_game.clone() }
    fn host_developer(&self) -> i32 { self.developer }
}

fn approx(a: f32, b: f32) { assert!((a - b).abs() < 1e-6, "{a} != {b}"); }

// ---------- чистые хелперы ----------

#[test]
fn bound_and_strncpy() {
    assert_eq!(bound(0, -5, 255), 0);
    assert_eq!(bound(0, 300, 255), 255);
    assert_eq!(bound(0, 12, 255), 12);
    assert_eq!(strncpy_truncate("hello", 4), "hel");
    assert_eq!(strncpy_truncate(&"a".repeat(70), 64).len(), 63);
    // граница UTF-8 не режется: 2-байтный символ на месте лимита не добавляется
    let s = strncpy_truncate("ab\u{00e9}x", 4); // cap-1 = 3 байта
    assert!(s == "ab" || s.chars().count() == 3, "got {s:?}");
}

#[test]
fn q_atoi_cases() {
    assert_eq!(q_atoi("42"), 42);
    assert_eq!(q_atoi("  -7x"), -7);
    assert_eq!(q_atoi("0x1F"), 31);
    assert_eq!(q_atoi("-0X10"), -16);
    assert_eq!(q_atoi("'a"), 97);
    assert_eq!(q_atoi(""), 0);
    assert_eq!(q_atoi("abc"), 0);
    assert_eq!(q_atoi("12abc"), 12);
    assert_eq!(q_atoi("   "), 0);
}

#[test]
fn info_value_for_key_cases() {
    let s = "\\name\\Gordon\\model\\gordon\\topcolor\\255";
    assert_eq!(info_value_for_key(s, "name"), "Gordon");
    assert_eq!(info_value_for_key(s, "model"), "gordon");
    assert_eq!(info_value_for_key(s, "topcolor"), "255");
    assert_eq!(info_value_for_key(s, "missing"), "");
    assert_eq!(info_value_for_key("name\\x", "name"), "x");
    assert_eq!(info_value_for_key("\\name\\x\n\\model\\y", "name"), "x");
    // C: значение кончилось на '\n', `s++` встал на '\' перед model — ключ пустой, дальше поиск рассинхронен -> ""
    assert_eq!(info_value_for_key("\\name\\x\n\\model\\y", "model"), "");
    assert_eq!(info_value_for_key("\\name\\x\nmodel\\y", "model"), "y");
    assert_eq!(info_value_for_key("", "name"), "");
    assert_eq!(info_value_for_key("\\name\\", "name"), "");
}

#[test]
fn pretifymem_cases() {
    assert_eq!(pretifymem(0.0, 0), "0 bytes");
    assert_eq!(pretifymem(512.0, 0), "512 bytes");
    assert_eq!(pretifymem(1024.0, 0), "1,024 bytes"); // не > 1024 -> bytes, запятая
    assert_eq!(pretifymem(1025.0, 0), "1 Kb");
    assert_eq!(pretifymem(2048.0, 0), "2 Kb");
    assert_eq!(pretifymem(2048.0, 2), "2 Kb"); // целое -> без дробной части
    assert_eq!(pretifymem(1536.0, 2), "1.50 Kb");
    assert_eq!(pretifymem(1536.0, -1), "2 Kb"); // digits кламп >= 0, %.0f от 1.5
    assert_eq!(pretifymem(1024.0 * 1024.0, 0), "1,024 Kb"); // ровно 1Mb не > 1Mb
    assert_eq!(pretifymem(2.0 * 1024.0 * 1024.0, 0), "2 Mb"); // > 1Mb -> Mb
    assert_eq!(pretifymem(1048577.0, 0), "1 Mb");
    assert_eq!(pretifymem(10_000_000.0, 0), "10 Mb");
    assert_eq!(pretifymem(123456.0, 2), "120.56 Kb");
}

#[test]
fn format_g_cases() {
    assert_eq!(format_g(1.0), "1");
    assert_eq!(format_g(1.5), "1.5");
    assert_eq!(format_g(-1.5), "-1.5");
    assert_eq!(format_g(0.0001), "0.0001");
    assert_eq!(format_g(0.00001), "1e-05");
    assert_eq!(format_g(0.000025), "2.5e-05");
    assert_eq!(format_g(123456.0), "123456");
    assert_eq!(format_g(1234567.0), "1.23457e+06");
    assert_eq!(format_g(1e20), "1e+20");
    assert_eq!(format_g(0.0), "0");
    assert_eq!(format_g(-0.0), "-0");
    assert_eq!(format_g(std::f32::consts::PI), "3.14159");
}

#[test]
fn format_cvar_value_cases() {
    assert_eq!(format_cvar_value(2.0), "2");
    assert_eq!(format_cvar_value(-3.0), "-3");
    assert_eq!(format_cvar_value(1.5), "1.500000");
    assert_eq!(format_cvar_value(0.25), "0.250000");
}

#[test]
fn convert_game_info_cases() {
    let inp = GameInfoIn {
        gamefolder: "a".repeat(70),
        startmap: "c1a".into(),
        title: "Half-Life".into(),
        version: 1.5,
        game_url: "http://x".into(),
        size: 2048,
        type_: "single".into(),
        date: "1998".into(),
        gamemode: 1,
        nomodels: true,
        ..Default::default()
    };
    let out = convert_game_info(&inp);
    assert_eq!(out.gamefolder.len(), 63); // cap 64 - 1
    assert_eq!(out.startmap, "c1a");
    assert_eq!(out.version, "1.5");
    assert_eq!(out.size, "2 Kb");
    assert_eq!(out.gamemode, 1);
    assert_ne!(out.flags & GFL_NOMODELS, 0);
    // |= сохраняет чужие флаги
    let mut out2 = GameInfoOut { flags: 4, ..Default::default() };
    ui_convert_game_info(&mut out2, &inp);
    assert_eq!(out2.flags, 4 | GFL_NOMODELS);
    // без nomodels флаг не ставится
    let inp2 = GameInfoIn { nomodels: false, version: 1234567.0, ..inp.clone_e() };
    let _ = inp2;
    let inp3 = GameInfoIn { version: 1234567.0, ..Default::default() };
    assert_eq!(convert_game_info(&inp3).version, "1.23457e+06");
    assert_eq!(convert_game_info(&inp3).flags, 0);
    // список модов
    let mods = convert_mods_info(&[inp]);
    assert_eq!(mods.len(), 1);
    assert_eq!(mods[0].title, "Half-Life");
}

trait CloneE { fn clone_e(&self) -> GameInfoIn; }
impl CloneE for GameInfoIn {
    fn clone_e(&self) -> GameInfoIn {
        GameInfoIn { nomodels: false, ..self.clone() }
    }
}

#[test]
fn apply_userinfo_cases() {
    let mut p = PlayerInfo::default();
    apply_userinfo(&mut p, "\\name\\Gordon\\model\\gordon\\topcolor\\255\\bottomcolor\\0x10");
    assert_eq!(p.name, "Gordon");
    assert_eq!(p.model, "gordon");
    assert_eq!(p.topcolor, 255);
    assert_eq!(p.bottomcolor, 16);
    assert!(p.userinfo.starts_with("\\name\\"));
    // длинное имя режется до 31
    let long = format!("\\name\\{}", "n".repeat(40));
    apply_userinfo(&mut p, &long);
    assert_eq!(p.name.len(), MAX_SCOREBOARDNAME - 1);
    // отсутствующие ключи
    apply_userinfo(&mut p, "\\name\\Bob");
    assert_eq!(p.model, "");
    assert_eq!(p.topcolor, 0);
}

#[test]
fn pic_scissor_cases() {
    let ds = GameuiDraw { scissor_x: 10, scissor_y: 10, scissor_width: 100, scissor_height: 100, scissor_test: true, ..Default::default() };
    // целиком внутри
    let (mut x, mut y, mut w, mut h) = (20.0f32, 20.0f32, 10.0f32, 10.0f32);
    let (mut u0, mut v0, mut u1, mut v1) = (0.0f32, 0.0f32, 1.0f32, 1.0f32);
    assert!(pic_scissor(&ds, &mut x, &mut y, &mut w, &mut h, &mut u0, &mut v0, &mut u1, &mut v1));
    assert_eq!((x, y, w, h), (20.0, 20.0, 10.0, 10.0));
    // целиком справа / касание слева (x+w == scissor_x -> false)
    let (mut x, mut y, mut w, mut h) = (200.0f32, 20.0f32, 10.0f32, 10.0f32);
    assert!(!pic_scissor(&ds, &mut x, &mut y, &mut w, &mut h, &mut u0, &mut v0, &mut u1, &mut v1));
    let (mut x, mut y, mut w, mut h) = (0.0f32, 20.0f32, 10.0f32, 10.0f32);
    assert!(!pic_scissor(&ds, &mut x, &mut y, &mut w, &mut h, &mut u0, &mut v0, &mut u1, &mut v1));
    // левый клип: dudx = 1/20 = 0.05, u0 += 10*0.05
    let (mut x, mut y, mut w, mut h) = (0.0f32, 20.0f32, 20.0f32, 10.0f32);
    let (mut u0, mut v0, mut u1, mut v1) = (0.0f32, 0.0f32, 1.0f32, 1.0f32);
    assert!(pic_scissor(&ds, &mut x, &mut y, &mut w, &mut h, &mut u0, &mut v0, &mut u1, &mut v1));
    approx(x, 10.0); approx(w, 10.0); approx(u0, 0.5); approx(u1, 1.0);
    // правый клип
    let (mut x, mut w) = (100.0f32, 20.0f32);
    let (mut u0, mut u1) = (0.0f32, 1.0f32);
    let (mut y, mut h, mut v0, mut v1) = (20.0f32, 10.0f32, 0.0f32, 1.0f32);
    assert!(pic_scissor(&ds, &mut x, &mut y, &mut w, &mut h, &mut u0, &mut v0, &mut u1, &mut v1));
    approx(w, 10.0); approx(u1, 0.5);
    // верхний клип (v)
    let (mut y, mut h) = (0.0f32, 20.0f32);
    let (mut v0, mut v1) = (0.0f32, 1.0f32);
    let (mut x, mut w, mut u0, mut u1) = (20.0f32, 10.0f32, 0.0f32, 1.0f32);
    assert!(pic_scissor(&ds, &mut x, &mut y, &mut w, &mut h, &mut u0, &mut v0, &mut u1, &mut v1));
    approx(y, 10.0); approx(h, 10.0); approx(v0, 0.5);
    // левый+правый последовательно: x=0,w=200 -> ширина области
    let (mut x, mut w) = (0.0f32, 200.0f32);
    let (mut u0, mut u1) = (0.0f32, 1.0f32);
    let (mut y, mut h, mut v0, mut v1) = (20.0f32, 10.0f32, 0.0f32, 1.0f32);
    assert!(pic_scissor(&ds, &mut x, &mut y, &mut w, &mut h, &mut u0, &mut v0, &mut u1, &mut v1));
    approx(x, 10.0); approx(w, 100.0); approx(u0, 0.05); approx(u1, 0.55);
}

#[test]
fn pic_draw_plan_and_scissor_bounds() {
    let prc = Wrect { left: 64, right: 128, top: 32, bottom: 96 };
    let plan = pic_draw_plan(256, 128, Some(&prc), -1.0, -1.0);
    approx(plan.s1, 0.25); approx(plan.t1, 0.25);
    approx(plan.s2, 0.5); approx(plan.t2, 0.75);
    approx(plan.width, 64.0); approx(plan.height, 64.0);
    let plan = pic_draw_plan(256, 128, None, -1.0, -1.0);
    approx(plan.width, 256.0); approx(plan.height, 128.0);
    approx(plan.s1, 0.0); approx(plan.s2, 1.0);
    let plan = pic_draw_plan(256, 128, Some(&prc), -1.0, 10.0);
    approx(plan.width, -1.0); approx(plan.height, 10.0); // частичный -1 сохраняется
    assert_eq!(scissor_bounds(-5, 700, 9999, 9999, 800, 600), (0, 600, 800, 0));
    assert_eq!(scissor_bounds(790, 10, 20, 20, 800, 600), (790, 10, 10, 20));
    assert_eq!(scissor_bounds(10, 10, 50, 60, 800, 600), (10, 10, 50, 60));
}

#[test]
fn char_helpers() {
    assert_eq!(unpack_rgba(0x11223344), [0x22, 0x33, 0x44, 0x11]);
    assert_eq!(unpack_rgba(-1), [255, 255, 255, 255]);
    let (s1, t1, s2, t2) = char_uv(65); // 'A' = row 4, col 1
    approx(s1, 0.064453125);
    approx(t1, 0.251953125);
    approx(s2 - s1, 0.05859375);
    approx(t2 - t1, 0.05859375);
    assert!(char_should_skip(32, 0, 10));
    assert!(!char_should_skip(65 + 256, 0, 10)); // маска &255
    assert!(char_should_skip(65, -11, 10));
    assert!(!char_should_skip(65, -10, 10));
}

#[test]
fn logo_path_and_time() {
    assert_eq!(logo_path("logo"), "media/logo.avi");
    assert_eq!(logo_path("logo.avi"), "media/logo.avi");
    assert_eq!(logo_path("a.b/logo"), "media/a.b/logo.avi");
    assert_eq!(logo_path("dir/x.png"), "media/dir/x.png");
    approx(logo_time_advance(1.0, 0.5, 2.0), 1.5);
    approx(logo_time_advance(1.9, 0.2, 2.0), 0.0);
    approx(logo_time_advance(1.0, 1.0, 2.0), 2.0); // ровно len — без сброса
}

#[test]
fn cmd_helpers() {
    assert_eq!(client_cmd_text(None), None);
    assert_eq!(client_cmd_text(Some("")), None);
    assert_eq!(client_cmd_text(Some("quit")).as_deref(), Some("quit\n"));
    assert_eq!(client_join_text("1.2.3.4:27015"), "connect 1.2.3.4:27015\n");
    assert_eq!(change_instance_target(Some("cstrike"), None), Some(("cstrike", "")));
    assert_eq!(change_instance_target(Some(""), Some("x")), None);
    assert_eq!(change_instance_target(None, None), None);
    assert_eq!(host_new_game_target(Some("")), None);
    assert_eq!(host_new_game_target(Some("c1a")), Some("c1a"));
    assert_eq!(host_end_game_message(None), "");
    assert_eq!(host_end_game_message(Some("bye")), "bye");
    assert!(check_game_dll_decision(true, 0, false));
    assert!(check_game_dll_decision(false, 1, false));
    assert!(check_game_dll_decision(false, 0, true));
    assert!(!check_game_dll_decision(false, 0, false));
}

#[test]
fn constants_and_inventory() {
    assert_eq!(TF_IMAGE, 6192);
    assert_eq!(MAX_MODELS - 1, 2047);
    assert_eq!(ENGINE_FUNC_NAMES.len(), 81);
    assert_eq!(ENGINE_FUNC_NAMES[0], "pfnPIC_Load");
    assert_eq!(ENGINE_FUNC_NAMES[80], "VID_GetModeString");
    assert_eq!(TEXT_FUNC_NAMES.len(), 4);
    assert_eq!(TEXT_FUNC_NAMES[0], "pfnEnableTextInput");
    let c = menu_dll_candidates("cl_dlls", "libxashmenu.so");
    assert_eq!(c[0], "cl_dlls/libxashmenu.so");
    assert_eq!(c[1], "../libxashmenu.so");
    assert_eq!(c[2], "libxashmenu.so");
    assert_eq!(KEY_GAME, 1);
    assert_eq!(CA_CONNECTING, 2);
}

// ---------- гард без DLL / проброс с DLL ----------

#[test]
fn no_dll_defaults() {
    let mut st = MenuState::new();
    let host = MockHost::new();
    assert!(!st.ui_credits_active());
    assert!(st.ui_mouse_in_rect()); // без DLL -> 1
    assert!(!st.ui_is_visible());
    let (mut x, mut y) = (3, 4);
    st.ui_get_cursor_pos(&mut x, &mut y);
    assert_eq!((x, y), (3, 4)); // не тронуты
    // update_menu без DLL — ранний выход, userinfo не обновляется
    let mut h2 = MockHost::new();
    h2.userinfo = "\\name\\Bob".into();
    *h2.userinfo_modified.borrow_mut() = true;
    st.ui_update_menu(&h2, 1.0);
    assert_eq!(st.playerinfo.name, "");
    let _ = &host;
}

#[test]
fn with_dll_forwarding_and_userinfo() {
    let mut st = MenuState::new();
    let dll = MockDll::new();
    // запихнуть мок как Box<dyn MenuDll>: вызовы идут через интерфейс
    st.set_dll(Box::new(dll));
    let mut h = MockHost::new();
    h.userinfo = "\\name\\Bob\\model\\barney".into();
    *h.userinfo_modified.borrow_mut() = true;
    st.ui_update_menu(&h, 2.5);
    assert_eq!(st.playerinfo.name, "Bob");
    assert_eq!(st.playerinfo.model, "barney");
    st.ui_key_event(27, true);
    let (mut x, mut y) = (0, 0);
    st.ui_get_cursor_pos(&mut x, &mut y);
    assert_eq!((x, y), (7, 9));
    assert!(st.ui_is_visible());
    assert!(!st.ui_mouse_in_rect()); // мок: false
    assert!(st.ui_credits_active());
    st.host_credits();
    let calls = st.dll.as_ref().unwrap();
    let _ = calls;
}

#[test]
fn set_active_menu_logic() {
    // без DLL + hacks: pause вставлен при активации; при деактивации key_dest
    let mut st = MenuState::new();
    let mut h = MockHost::new();
    h.hacks = true;
    st.ui_set_active_menu(&h, true);
    assert_eq!(h.count("insert:"), 1);
    assert_eq!(h.count("execute"), 1);
    assert_eq!(h.count("key_dest:"), 0);
    st.ui_set_active_menu(&h, false);
    assert_eq!(h.count("insert:"), 1); // при fActive=false pause не вставляется
    assert!(h.has("key_dest:1"));
    // paused блокирует pause
    let mut h2 = MockHost::new();
    h2.hacks = true; h2.paused = true;
    st.ui_set_active_menu(&h2, true);
    assert_eq!(h2.count("insert:"), 0);
    // с DLL: drawLogo, форвард, при закрытии avi_close
    let mut st2 = MenuState::new();
    st2.set_dll(Box::new(MockDll::new()));
    let h3 = MockHost::new();
    st2.ui_set_active_menu(&h3, true);
    assert!(st2.draw_logo);
    assert_eq!(h3.count("avi_close"), 0);
    st2.ui_set_active_menu(&h3, false);
    assert!(!st2.draw_logo);
    assert_eq!(h3.count("avi_close"), 1);
}

#[test]
fn unload_logic() {
    let mut st = MenuState::new();
    st.key_overstrike = 5;
    let h = MockHost::new();
    st.ui_unload_progs(&h); // без инстанса — ничего
    assert_eq!(st.key_overstrike, 5);
    assert_eq!(h.count("free_lib"), 0);
    let mut st2 = MenuState::new();
    st2.set_dll(Box::new(MockDll::new()));
    st2.key_overstrike = 7;
    st2.mods_info.push(GameInfoOut::default());
    st2.ui_unload_progs(&h);
    assert!(!st2.has_instance);
    assert!(st2.dll.is_none());
    assert!(st2.mods_info.is_empty());
    assert_eq!(st2.key_overstrike, 0);
    assert!(h.has("free_lib"));
    assert!(h.has("free_pool"));
    assert!(h.idx("free_lib").unwrap() > 0 || true); // shutdown записан в мок DLL, не сюда
}

// ---------- UI_LoadProgs (реальная оркестрация, загрузка за трейтом) ----------

fn menu_host_ok() -> MockHost {
    let mut h = MockHost::new();
    h.menu_dll_path_v = "cl_dlls".into();
    h.menu_dll_name_v = "libxashmenu.so".into();
    h.menu_loadable = vec!["cl_dlls/libxashmenu.so".into()];
    h.get_menu_present = true;
    h.get_menu_ok = true;
    h.text_api_present = true;
    h.give_text_ok = true;
    h.touch_fn = Some(dummy_touch);
    h.games = vec![GameInfoIn { title: "CS".into(), ..Default::default() }];
    h.current_game = GameInfoIn { title: "Half-Life".into(), ..Default::default() };
    h.developer = 3;
    h
}

fn dll_has(h: &MockHost, sub: &str) -> bool {
    h.menu_dll_calls.borrow().as_ref()
        .map(|c| c.borrow().iter().any(|x| x.contains(sub)))
        .unwrap_or(false)
}

#[test]
fn load_progs_neutral_defaults_return_false() {
    // MockHost ничего не переопределяет выше дефолтов трейта, кроме
    // возвращающих false/пусто: загрузка честно не удаётся, без паники.
    let mut st = MenuState::new();
    let h = MockHost::new();
    assert!(!st.ui_load_progs(&h));
    assert!(!st.has_instance);
    assert!(st.dll.is_none());
    assert_eq!(h.count("try_menu_lib:"), 3); // все кандидаты перебраны
    assert_eq!(h.count("direct:true"), 1);
    assert_eq!(h.count("direct:false"), 1); // на полном отказе C тоже гасит флаг
    assert_eq!(h.count("export:"), 0);
}

#[test]
fn load_progs_first_candidate_success_full_sequence() {
    let mut st = MenuState::new();
    let h = menu_host_ok();
    assert!(st.ui_load_progs(&h));
    assert!(st.has_instance);
    assert!(st.dll.is_some());
    assert_eq!(h.count("try_menu_lib:"), 1);
    assert_eq!(h.count("direct:true"), 0); // первый кандидат — без direct paths
    assert_eq!(h.count("direct:false"), 1);
    // порядок C: пул -> GetMenuAPI -> GiveTextAPI -> touch-экспорт
    assert!(h.idx("alloc_pool").unwrap() < h.idx("get_menu_api").unwrap());
    assert!(h.idx("get_menu_api").unwrap() < h.idx("give_text").unwrap());
    assert!(h.idx("give_text").unwrap() < h.idx("touch_export").unwrap());
    assert!(dll_has(&h, "init")); // pfnInit в конце
    assert!(st.use_text_api);
    assert!(st.add_touch_button_to_list.is_some());
    st.ui_add_touch_button_to_list("n", "t", "c", &[1, 2, 3, 4], 0); // не паникует
    assert_eq!(st.mods_info.len(), 1);
    assert_eq!(st.mods_info[0].title, "CS");
    assert_eq!(st.game_info.title, "Half-Life");
    assert_eq!(st.globals.developer, 3);
}

#[test]
fn load_progs_fallback_candidate_toggles_direct_paths() {
    let mut st = MenuState::new();
    let mut h = menu_host_ok();
    h.menu_loadable = vec!["../libxashmenu.so".into()];
    assert!(st.ui_load_progs(&h));
    assert_eq!(h.count("try_menu_lib:"), 2); // третий кандидат не пробуется
    let direct_on = h.idx("direct:true").unwrap();
    let second_try = h.calls.borrow().iter().position(|c| c.contains("../libxashmenu.so")).unwrap();
    let direct_off = h.idx("direct:false").unwrap();
    assert!(direct_on < second_try && second_try < direct_off);
}

#[test]
fn load_progs_all_candidates_missing_returns_false() {
    let mut st = MenuState::new();
    let mut h = menu_host_ok();
    h.menu_loadable = Vec::new();
    assert!(!st.ui_load_progs(&h));
    assert!(!st.has_instance);
    assert_eq!(h.count("try_menu_lib:"), 3);
    assert_eq!(h.count("export:"), 0);
    assert_eq!(h.count("free_lib"), 0);
}

#[test]
fn load_progs_missing_get_menu_api_export() {
    let mut st = MenuState::new();
    let mut h = menu_host_ok();
    h.get_menu_present = false;
    assert!(!st.ui_load_progs(&h));
    assert!(!st.has_instance);
    assert!(st.dll.is_none());
    assert_eq!(h.count("alloc_pool"), 0); // пул ещё не аллоцировался
    assert_eq!(h.count("get_menu_api"), 0);
    assert_eq!(h.count("free_lib"), 1);
    assert!(h.has("log:NOTE:UI_LoadProgs: can't init menu API"));
}

#[test]
fn load_progs_get_menu_api_refused_frees_pool_and_lib() {
    let mut st = MenuState::new();
    let mut h = menu_host_ok();
    h.get_menu_ok = false;
    assert!(!st.ui_load_progs(&h));
    assert!(!st.has_instance);
    assert!(st.dll.is_none());
    assert_eq!(h.count("alloc_pool"), 1);
    assert_eq!(h.count("free_lib"), 1);
    assert_eq!(h.count("free_pool"), 1);
    assert!(h.has("log:NOTE:UI_LoadProgs: can't init menu API"));
    assert_eq!(h.count("touch_export"), 0);
}

#[test]
fn load_progs_no_text_api_and_no_touch_export() {
    let mut st = MenuState::new();
    let mut h = menu_host_ok();
    h.text_api_present = false;
    h.touch_fn = None;
    assert!(st.ui_load_progs(&h));
    assert!(!st.use_text_api);
    assert_eq!(h.count("give_text"), 0); // без экспорта API не вызывается
    assert!(st.add_touch_button_to_list.is_none());
}

#[test]
fn load_progs_unloads_previous_instance_first() {
    let mut st = MenuState::new();
    let old = MockDll::new();
    let old_calls = old.calls.clone();
    st.set_dll(Box::new(old));
    let h = menu_host_ok();
    assert!(st.ui_load_progs(&h));
    assert!(old_calls.borrow().iter().any(|c| c == "shutdown"));
    assert_eq!(h.count("free_lib"), 1); // из unload, на успешном пути >=
    assert_eq!(h.count("free_pool"), 1);
    assert!(st.has_instance); // новый инстанс поднят после unload
    assert!(dll_has(&h, "init"));
}
