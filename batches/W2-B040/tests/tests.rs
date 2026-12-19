use std::os::raw::c_char;
use std::mem::{size_of, align_of};
use w2_b040::*;

fn tok(data: &[u8]) -> (Vec<u8>, Option<Vec<u8>>) {
    let mut token = [0u8; 256];
    let rest = COM_ParseFile(data, &mut token);
    let tlen = token.iter().position(|&b| b == 0).unwrap_or(256);
    (token[..tlen].to_vec(), rest.map(|r| r.to_vec()))
}

#[test]
fn const_spot_checks() {
    assert_eq!(MAX_STRING, 256);
    assert_eq!(MAX_INFO_STRING, 256);
    assert_eq!(MAX_SYSPATH, 4096);
    assert_eq!(MAX_MODS, 512);
    assert_eq!(BIT(0), 1);
    assert_eq!(BIT(27), 1 << 27);
    assert_eq!(XASH_VERSION, "0.19.3");
    assert!((BASED_VERSION - 0.98).abs() < 1e-6);
    assert_eq!(MIN_FPS, 15.0);
    assert_eq!(MAX_FPS, 500.0);
    assert_eq!(MAX_FRAMETIME, 0.1);
    assert_eq!(MIN_FRAMETIME, 0.000001);
    assert_eq!(MAX_CMD_TOKENS, 80);
    assert_eq!(MAX_ENTNUMBER, 99999);
    assert_eq!(MAX_HEARTBEAT, -99999);
    assert_eq!(QCHAR_WIDTH, 16);
    assert_eq!(CIN_MAIN, 0);
    assert_eq!(CIN_LOGO, 1);
    assert_eq!(MAX_NUM_ARGVS, 128);
    assert_eq!(CS_SIZE, 64);
    assert_eq!(CS_TIME, 16);
    assert_eq!(MAX_DECALS, 512);
    assert_eq!(MAX_STATIC_ENTITIES, 512);
    assert_eq!(FORCE_DRAW_VERSION_TIME, 5.0);
    assert_eq!(MAX_GAMMA, 7.0);
    assert_eq!(MIN_GAMMA, 1.8);
    assert_eq!(GAME_NORMAL, 0);
    assert_eq!(GAME_SINGLEPLAYER_ONLY, 1);
    assert_eq!(GAME_MULTIPLAYER_ONLY, 2);
    assert_eq!(MAX_MAP_HULLS, 4);
    assert_eq!(NUM_AMBIENTS, 4);
    assert_eq!(ENGINE_DISABLE_HDTEXTURES, 1 << 6);
    assert_eq!(D_INFO, 1); assert_eq!(D_WARN, 2); assert_eq!(D_ERROR, 3);
    assert_eq!(D_AICONSOLE, 4); assert_eq!(D_NOTE, 5);
    assert_eq!(DXT_ENCODE_DEFAULT, 0);
    assert_eq!(DXT_ENCODE_ALPHA_SDF, 0x1A04);
    assert_eq!(DXT_ENCODE_NORMAL_AG_AZIMUTHAL, 0x1A09);
    assert_eq!(INPUT_DEVICE_MOUSE, 1);
    assert_eq!(INPUT_DEVICE_TOUCH, 2);
    assert_eq!(INPUT_DEVICE_JOYSTICK, 4);
    assert_eq!(INPUT_DEVICE_VR, 8);
    // enum spot checks
    assert_eq!(instance_t::HOST_DEDICATED as i32, 2);
    assert_eq!(host_state::HOST_CRASHED as i32, 7);
    assert_eq!(keydest_t::key_message as i32, 3);
    assert_eq!(rdtype_t::RD_PACKET as i32, 2);
    assert_eq!(messagelevel_t::PRINT_CHAT as i32, 3);
    assert_eq!(netsrc_t::NS_COUNT as i32, 2);
    assert_eq!(pixformat_t::PF_TOTALCOUNT as i32, 10);
    assert_eq!(pixformat_t::PF_DXT1 as i32, 7);
    assert_eq!(ilFlags_t::IL_DDS_HARDWARE as i32, 16);
    assert_eq!(imgFlags_t::IMAGE_FLIP_X as i32, 1 << 16);
    assert_eq!(imgFlags_t::IMAGE_ROT180 as i32, (1 << 16) | (1 << 17));
    assert_eq!(imgFlags_t::IMAGE_ROT270 as i32, (1 << 16) | (1 << 17) | (1 << 18));
    assert_eq!(imgFlags_t::IMAGE_REMAP as i32, 1 << 27);
    assert_eq!(pixfilter_t::NUM_FILTERS as i32, 4);
    assert_eq!(flFlags_t::FILTER_GRAYSCALE as i32, 1);
    assert_eq!(sndformat_t::WF_TOTALCOUNT as i32, 3);
    assert_eq!(slFlags_t::SL_ALLOW_OVERWRITE as i32, 4);
    assert_eq!(sndFlags_t::SOUND_CONVERT16BIT as i32, 1 << 13);
    assert_eq!(modtype_t::mod_bad as i32, -1);
    assert_eq!(size_of::<string>(), 256);
    assert_eq!(size_of::<fs_offset_t>(), 8);
}

#[test]
fn size_smoke() {
    // MD5Context: 4*4 + 2*4 + 64 = 88, align 4
    assert_eq!(size_of::<MD5Context_t>(), 88);
    assert_eq!(align_of::<MD5Context_t>(), 4);
    // field_t: [256]char + 3*int
    assert_eq!(size_of::<field_t>(), 256 + 12);
    // bpc_desc: int + char[16] + uint + int = 28
    assert_eq!(size_of::<bpc_desc_t>(), 28);
    // imgfilter: int, float, float, enum, uint = 20
    assert_eq!(size_of::<imgfilter_t>(), 20);
    // netadr (dedup): enum(4) + ip[4] + ipx[10] + port(2) = 20, align 4
    assert_eq!(size_of::<netadr_t>(), 20);
    assert_eq!(size_of::<rectf_t>(), 16);
    assert_eq!(size_of::<qboolean>(), 4);
    // soundlist/rgbdata/wavdata: smoke >0 and alignment 8 (указатель/f64/size_t)
    assert!(size_of::<soundlist_t>() >= 64 + 2 + 12 + 12 + 3);
    assert_eq!(align_of::<soundlist_t>(), 8);
    assert_eq!(align_of::<rgbdata_t>(), 8);
    assert_eq!(align_of::<wavdata_t>(), 8);
    assert!(size_of::<gameinfo_t>() > 64 * 10);
    assert!(size_of::<sysinfo_t>() > 512 * 8);
    assert!(size_of::<host_parm_t>() > size_of::<MD5Context_t>());
    // порядок полей gameinfo: gamefolder в начале
    assert_eq!(std::mem::offset_of!(gameinfo_s, gamefolder), 0);
    assert_eq!(std::mem::offset_of!(MD5Context_t, r#in), 24);
    assert_eq!(std::mem::offset_of!(field_t, cursor), 256);
}

#[test]
fn parse_file_basics() {
    // обычное слово, остаток указывает на пробел
    let (t, r) = tok(b"hello world");
    assert_eq!(t, b"hello");
    assert_eq!(r.as_deref(), Some(&b" world"[..]));
    // пропуск пробелов
    let (t, _) = tok(b"   \t\n  abc");
    assert_eq!(t, b"abc");
    // конец данных / только пробелы -> None (C: NULL), токен пуст
    let (t, r) = tok(b"   ");
    assert!(r.is_none() && t.is_empty());
    let (t, r) = tok(b"");
    assert!(r.is_none() && t.is_empty());
    // слово до конца данных: остаток Some("") (C: указатель на '\0', не NULL)
    let (t, r) = tok(b"abc");
    assert_eq!(t, b"abc");
    assert_eq!(r.as_deref(), Some(&b""[..]));
    // // коммент до конца строки, затем токен
    let (t, _) = tok(b"// comment\nnext");
    assert_eq!(t, b"next");
    // // коммент до EOF -> None
    let (_, r) = tok(b"// only comment");
    assert!(r.is_none());
    // кавычки
    let (t, r) = tok(b"\"hello world\" rest");
    assert_eq!(t, b"hello world");
    assert_eq!(r.as_deref(), Some(&b" rest"[..]));
    // экранированная кавычка внутри quoted
    let (t, _) = tok(b"\"a\\\"b\"");
    assert_eq!(t, b"a\"b");
    // незакрытая кавычка: токен собран, остаток Some("")
    let (t, r) = tok(b"\"unterminated");
    assert_eq!(t, b"unterminated");
    assert_eq!(r.as_deref(), Some(&b""[..]));
    // одиночные символы
    for (inp, expect) in [(b"{" as &[u8], b"{" as &[u8]), (b"}", b"}"), (b"(", b"("), (b")", b")"), (b"'", b"'"), (b",", b",")] {
        let (t, _) = tok(inp);
        assert_eq!(&t[..], expect);
    }
    // слово, заканчивающееся разделителем: разделитель — следующий токен
    let (t, r) = tok(b"abc{def");
    assert_eq!(t, b"abc");
    assert_eq!(r.as_deref(), Some(&b"{def"[..]));
    let (t2, _) = tok(&r.unwrap());
    assert_eq!(t2, b"{");
    // цепочка: слово пробел слово
    let (t1, r1) = tok(b"one two three");
    let (t2, r2) = tok(&r1.unwrap());
    let (t3, _) = tok(&r2.unwrap());
    assert_eq!((t1.as_slice(), t2.as_slice(), t3.as_slice()), (b"one".as_slice(), b"two".as_slice(), b"three".as_slice()));
}

#[test]
fn fix_slashes_and_memfgets() {
    let mut s = *b"a\\b\\c/d";
    COM_FixSlashes(&mut s);
    assert_eq!(&s, b"a/b/c/d");
    let mut empty: [u8; 0] = [];
    COM_FixSlashes(&mut empty);

    // MemFgets: строки с \n включительно, потом хвост без \n, потом None
    let mem = b"line1\nline2\ntail";
    let mut pos: i32 = 0;
    let mut buf = [0u8; 64];
    assert_eq!(COM_MemFgets(mem, &mut pos, &mut buf), Some(6));
    assert_eq!(&buf[..6], b"line1\n");
    assert_eq!(buf[6], 0);
    assert_eq!(COM_MemFgets(mem, &mut pos, &mut buf), Some(6));
    assert_eq!(COM_MemFgets(mem, &mut pos, &mut buf), Some(4));
    assert_eq!(&buf[..4], b"tail");
    assert_eq!(COM_MemFgets(mem, &mut pos, &mut buf), None);
    // маленький буфер: читается bufferSize-1
    let mut pos2: i32 = 0;
    let mut small = [0u8; 4];
    assert_eq!(COM_MemFgets(b"abcdef", &mut pos2, &mut small), Some(3));
    assert_eq!(&small[..3], b"abc");
    assert_eq!(COM_MemFgets(b"abcdef", &mut pos2, &mut small), Some(3));
    assert_eq!(COM_MemFgets(b"abcdef", &mut pos2, &mut small), None);
    // пусто / pos за концом
    let mut p3: i32 = 5;
    assert_eq!(COM_MemFgets(b"", &mut p3, &mut buf), None);
}

#[test]
fn helpers_and_model() {
    assert_eq!(ColorIndex('0' as c_char), 0);
    assert_eq!(ColorIndex('9' as c_char), 1);
    assert_eq!(ColorIndex('8' as c_char), 0);
    assert!(IsColorString(b"^1abc"));
    assert!(!IsColorString(b"^abc"));
    assert!(!IsColorString(b"x1"));
    assert!(!IsColorString(b"^"));
    assert!(!IsColorString(b""));
    assert!(ImageDXT(pixformat_t::PF_DXT5));
    assert!(!ImageDXT(pixformat_t::PF_RGBA_32));
    assert_eq!(LittleLong(0x01020304), 0x01020304u32 as i32);
    assert_eq!(LittleFloat(1.5), 1.5);
    let mut v: i32 = -5;
    LittleLongSW(&mut v);
    assert_eq!(v, -5);
    assert!(mod_allow_materials_logic(true, 1, 0));
    assert!(!mod_allow_materials_logic(true, 1, ENGINE_DISABLE_HDTEXTURES));
    assert!(!mod_allow_materials_logic(false, 1, 0));
    assert!(!mod_allow_materials_logic(true, 0, 0));

    // pfnGetModelType / Bounds: NULL и валидный (частичный dedup model_t)
    assert_eq!(pfnGetModelType(std::ptr::null()), -1);
    let m = model_t { r#type: modtype_t::mod_sprite, mins: [-1.0, -2.0, -3.0], maxs: [1.0, 2.0, 3.0] };
    assert_eq!(pfnGetModelType(&m), 1);
    let (mut mins, mut maxs) = ([9.0; 3], [9.0; 3]);
    pfnGetModelBounds(&m, Some(&mut mins), Some(&mut maxs));
    assert_eq!(mins, [-1.0, -2.0, -3.0]);
    assert_eq!(maxs, [1.0, 2.0, 3.0]);
    pfnGetModelBounds(std::ptr::null(), Some(&mut mins), Some(&mut maxs));
    assert_eq!(mins, [0.0; 3]);
    assert_eq!(maxs, [0.0; 3]);
    // None-выходы не падают
    pfnGetModelBounds(&m, None, None);
    pfnGetModelBounds(std::ptr::null(), None, None);

    // career/tutor: C-оригиналы возвращают 0 / пустые
    assert_eq!(pfnIsCareerMatch(), 0);
    assert_eq!(pfnGetTimesTutorMessageShown(3), 0);
    pfnRegisterTutorMessageShown(1);
    pfnProcessTutorMessageDecayBuffer(std::ptr::null_mut(), 0);
    pfnConstructTutorMessageDecayBuffer(std::ptr::null_mut(), 0);
    pfnResetTutorMessageDecayData();
}

#[test]
fn defaults_are_zero() {
    let g = gameinfo_t::default();
    assert_eq!(g.version, 0.0);
    assert_eq!(g.gamemode, 0);
    assert_eq!(g.secure, qboolean::False);
    let h = host_parm_t::default();
    assert_eq!(h.state, host_state::HOST_INIT);
    assert_eq!(h.r#type, instance_t::HOST_UNKNOWN);
    assert_eq!(h.developer, 0);
    assert!(h.mempool.is_null() && h.hWnd.is_null());
    let md5 = MD5Context_t::default();
    assert_eq!(md5.buf, [0; 4]);
}

// ================= REALIZATION: мок CommonEngine + тесты заменённых заглушек =================

use std::cell::RefCell;
use std::ffi::CString;
use std::os::raw::{c_int, c_void};

#[derive(Default)]
struct MockEngine {
    developer: c_int,
    root_dir: Vec<u8>,
    game_folder: Option<Vec<u8>>,
    disk_path: Option<Vec<u8>>,
    load_data: Option<Vec<u8>>,
    file_sizes: Vec<(Vec<u8>, fs_offset_t)>,
    file_times: Vec<(Vec<u8>, fs_offset_t)>,
    allocated: usize, // адрес, который mem_is_allocated_ext считает своим
    cvar_ptr: *mut cvar_t,
    find_ptr: *mut cvar_t,
    seq_ptr: *mut c_void,
    added_dirs: RefCell<Vec<(Vec<u8>, c_int)>>,
    sys_prints: RefCell<Vec<Vec<u8>>>,
    msgs: RefCell<Vec<Vec<u8>>>,
    msg_devs: RefCell<Vec<(c_int, Vec<u8>)>>,
    breaks: RefCell<Vec<Vec<u8>>>,
    cvar_gets: RefCell<Vec<(Option<Vec<u8>>, Option<Vec<u8>>, c_int, Vec<u8>)>>,
    find_names: RefCell<Vec<Option<Vec<u8>>>>,
    cmds: RefCell<Vec<Vec<u8>>>,
    mem_freed: RefCell<Vec<usize>>,
    load_names: RefCell<Vec<Vec<u8>>>,
    seq_gets: RefCell<Vec<(Option<Vec<u8>>, Option<Vec<u8>>)>>,
    seq_picks: RefCell<Vec<(Option<Vec<u8>>, c_int)>>,
    last_load_ptr: RefCell<usize>,
}

impl CommonEngine for MockEngine {
    fn fs_file_size(&self, filename: Option<&[u8]>) -> fs_offset_t {
        filename
            .and_then(|n| self.file_sizes.iter().find(|(k, _)| k == n))
            .map(|(_, v)| *v)
            .unwrap_or(0)
    }
    fn fs_add_game_directory(&self, dir: &[u8], flags: c_int) {
        self.added_dirs.borrow_mut().push((dir.to_vec(), flags));
    }
    fn fs_get_disk_path(&self, _filename: Option<&[u8]>) -> Option<Vec<u8>> {
        self.disk_path.clone()
    }
    fn fs_load_file(&self, filename: &[u8]) -> Option<(*mut byte, fs_offset_t)> {
        self.load_names.borrow_mut().push(filename.to_vec());
        let data = self.load_data.clone()?;
        let len = data.len() as fs_offset_t;
        // Утечённая копия: настоящий движок отдал бы Mem_Alloc-буфер,
        // который COM_LoadFile обязан освободить через mem_free (мок только записывает).
        let ptr = Box::leak(data.into_boxed_slice()).as_mut_ptr();
        *self.last_load_ptr.borrow_mut() = ptr as usize;
        Some((ptr, len))
    }
    fn fs_file_time(&self, filename: Option<&[u8]>) -> fs_offset_t {
        filename
            .and_then(|n| self.file_times.iter().find(|(k, _)| k == n))
            .map(|(_, v)| *v)
            .unwrap_or(-1)
    }
    fn mem_is_allocated_ext(&self, _mempool: *mut byte, data: *mut c_void) -> bool {
        self.allocated != 0 && data as usize == self.allocated
    }
    fn mem_free(&self, data: *mut c_void) {
        self.mem_freed.borrow_mut().push(data as usize);
    }
    fn cvar_get(
        &self,
        name: Option<&[u8]>,
        value: Option<&[u8]>,
        flags: c_int,
        description: &[u8],
    ) -> *mut cvar_t {
        self.cvar_gets.borrow_mut().push((
            name.map(|b| b.to_vec()),
            value.map(|b| b.to_vec()),
            flags,
            description.to_vec(),
        ));
        self.cvar_ptr
    }
    fn cvar_find_var(&self, name: Option<&[u8]>) -> *mut cvar_t {
        self.find_names.borrow_mut().push(name.map(|b| b.to_vec()));
        self.find_ptr
    }
    fn cmd_add_client_command(&self, cmd_name: &[u8], _func: xcommand_t) {
        self.cmds.borrow_mut().push(cmd_name.to_vec());
    }
    fn sys_print(&self, msg: &[u8]) {
        self.sys_prints.borrow_mut().push(msg.to_vec());
    }
    fn msg(&self, msg: &[u8]) {
        self.msgs.borrow_mut().push(msg.to_vec());
    }
    fn msg_dev(&self, level: c_int, msg: &[u8]) {
        self.msg_devs.borrow_mut().push((level, msg.to_vec()));
    }
    fn sys_break(&self, msg: &[u8]) {
        self.breaks.borrow_mut().push(msg.to_vec());
    }
    fn developer(&self) -> c_int {
        self.developer
    }
    fn root_dir(&self) -> Vec<u8> {
        self.root_dir.clone()
    }
    fn game_folder(&self) -> Option<Vec<u8>> {
        self.game_folder.clone()
    }
    fn sequence_get(&self, f: Option<&[u8]>, e: Option<&[u8]>) -> *mut c_void {
        self.seq_gets
            .borrow_mut()
            .push((f.map(|b| b.to_vec()), e.map(|b| b.to_vec())));
        self.seq_ptr
    }
    fn sequence_pick_sentence(
        &self,
        g: Option<&[u8]>,
        pick: c_int,
        picked: *mut c_int,
    ) -> *mut c_void {
        self.seq_picks
            .borrow_mut()
            .push((g.map(|b| b.to_vec()), pick));
        if !picked.is_null() {
            unsafe { *picked = 7; }
        }
        self.seq_ptr
    }
}

fn cs(s: &str) -> CString {
    CString::new(s).unwrap()
}

fn out_bytes(buf: &[c_char]) -> Vec<u8> {
    let bytes = unsafe {
        std::slice::from_raw_parts(buf.as_ptr() as *const u8, buf.len())
    };
    let n = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    bytes[..n].to_vec()
}

#[test]
fn file_size_and_add_app_dir_real() {
    let mut m = MockEngine::default();
    m.file_sizes.push((b"a.txt".to_vec(), 777));
    let a = cs("a.txt");
    assert_eq!(COM_FileSize_with(&m, a.as_ptr()), 777);
    assert_eq!(COM_FileSize_with(&m, std::ptr::null()), 0);
    let miss = cs("missing");
    assert_eq!(COM_FileSize_with(&m, miss.as_ptr()), 0);

    // валидный вызов: dir = "base/", флаги FS_CUSTOM_PATH|FS_NOWRITE_PATH
    let base = cs("base");
    let app = cs("whatever");
    COM_AddAppDirectoryToSearchPath_with(&m, base.as_ptr(), app.as_ptr());
    assert_eq!(
        m.added_dirs.borrow().as_slice(),
        &[(b"base/".to_vec(), FS_CUSTOM_PATH | FS_NOWRITE_PATH)]
    );
    // NULL app/base: MsgDev(D_ERROR, ...) и никакого добавления
    COM_AddAppDirectoryToSearchPath_with(&m, base.as_ptr(), std::ptr::null());
    COM_AddAppDirectoryToSearchPath_with(&m, std::ptr::null(), app.as_ptr());
    assert_eq!(m.added_dirs.borrow().len(), 1);
    let devs = m.msg_devs.borrow();
    assert_eq!(devs.len(), 2);
    assert_eq!(devs[0].0, D_ERROR);
    assert_eq!(
        devs[0].1,
        b"COM_AddDirectorySearchPath: bad directory or appname\n"
    );
    // пустое base (не NULL) — C пропускает: dir = "/"
    let empty = cs("");
    COM_AddAppDirectoryToSearchPath_with(&m, empty.as_ptr(), app.as_ptr());
    assert_eq!(m.added_dirs.borrow()[1].0, b"/");
}

#[test]
fn expand_filename_real() {
    let mut m = MockEngine::default();
    m.root_dir = b"root".to_vec();
    m.disk_path = Some(b"valve/file.txt".to_vec());
    let f = cs("file.txt");

    let mut out = [0 as c_char; 64];
    assert_eq!(COM_ExpandFilename_with(&m, f.as_ptr(), out.as_mut_ptr(), 64), 1);
    assert_eq!(out_bytes(&out), b"root/valve/file.txt");

    // длина результата (20) > size (10) -> 0
    let mut small = [0 as c_char; 10];
    assert_eq!(COM_ExpandFilename_with(&m, f.as_ptr(), small.as_mut_ptr(), 10), 0);
    // квирк C: длина == size (19) проходит проверку `>`, Q_strncpy режет последний символ
    let mut exact = [0 as c_char; 19];
    assert_eq!(COM_ExpandFilename_with(&m, f.as_ptr(), exact.as_mut_ptr(), 19), 1);
    assert_eq!(out_bytes(&exact), b"root/valve/file.tx");

    // гварды
    assert_eq!(COM_ExpandFilename_with(&m, std::ptr::null(), out.as_mut_ptr(), 64), 0);
    let empty = cs("");
    assert_eq!(COM_ExpandFilename_with(&m, empty.as_ptr(), out.as_mut_ptr(), 64), 0);
    assert_eq!(COM_ExpandFilename_with(&m, f.as_ptr(), std::ptr::null_mut(), 64), 0);
    assert_eq!(COM_ExpandFilename_with(&m, f.as_ptr(), out.as_mut_ptr(), 0), 0);
    assert_eq!(COM_ExpandFilename_with(&m, f.as_ptr(), out.as_mut_ptr(), -3), 0);
    // нет диска-пути -> 0
    let m2 = MockEngine::default();
    assert_eq!(COM_ExpandFilename_with(&m2, f.as_ptr(), out.as_mut_ptr(), 64), 0);
}

#[test]
fn cache_check_and_free_file_real() {
    let sentinel = 0x777usize as *mut c_void;
    let mut m = MockEngine::default();
    m.allocated = sentinel as usize;
    let ok = cache_user_t { data: sentinel };
    assert_eq!(Cache_Check_with(&m, std::ptr::null_mut(), &ok as *const _ as *mut _), sentinel);
    let empty = cache_user_t::default();
    assert!(Cache_Check_with(&m, std::ptr::null_mut(), &empty as *const _ as *mut _).is_null());
    let foreign = cache_user_t { data: 0x999usize as *mut c_void };
    assert!(Cache_Check_with(&m, std::ptr::null_mut(), &foreign as *const _ as *mut _).is_null());
    assert!(Cache_Check_with(&m, std::ptr::null_mut(), std::ptr::null_mut()).is_null());

    COM_FreeFile(std::ptr::null_mut()); // free(NULL) — no-op, без падений
}

#[test]
fn load_file_real_and_hooks() {
    let mut m = MockEngine::default();
    m.load_data = Some(b"abc\\def".to_vec()); // содержимое как есть (7 байт)
    let f = cs("dir\\file.txt");
    let mut len: c_int = -123;
    let p = COM_LoadFile_with(&m, f.as_ptr(), 5, &mut len);
    assert!(!p.is_null());
    assert_eq!(len, 7);
    let got = unsafe { std::slice::from_raw_parts(p, 8) };
    assert_eq!(&got[..7], b"abc\\def");
    assert_eq!(got[7], 0); // file[iLength] = '\0'
    // имя прошло через COM_FixSlashes до FS_LoadFile
    assert_eq!(m.load_names.borrow().as_slice(), &[b"dir/file.txt".to_vec()]);
    // исходный FS-буфер освобождён через шлюз
    assert_eq!(m.mem_freed.borrow().as_slice(), &[*m.last_load_ptr.borrow()]);
    COM_FreeFile(p as *mut c_void); // настоящий libc free результата

    // COM_LoadFileForMe_with: тот же результат без ASSERT-хука
    let p2 = COM_LoadFileForMe_with(&m, f.as_ptr(), &mut len);
    assert!(!p2.is_null() && len == 7);
    assert!(m.breaks.borrow().is_empty());
    COM_FreeFile(p2 as *mut c_void);

    // usehunk != 5: Sys_Break ушёл в шлюз, загрузка продолжается (C-семантика Sys_Break — fatal на движке)
    let p3 = COM_LoadFile_with(&m, f.as_ptr(), 0, &mut len);
    assert!(!p3.is_null());
    assert_eq!(m.breaks.borrow().len(), 1);
    assert!(m.breaks.borrow()[0].starts_with(b"assert failed"));
    COM_FreeFile(p3 as *mut c_void);

    // пустое/NULL имя: *pLength = 0, NULL, FS не дёргается
    let before = m.load_names.borrow().len();
    let empty = cs("");
    assert!(COM_LoadFile_with(&m, empty.as_ptr(), 5, &mut len).is_null() && len == 0);
    len = 55;
    assert!(COM_LoadFileForMe_with(&m, std::ptr::null(), &mut len).is_null() && len == 0);
    assert!(COM_LoadFileForMe_with(&m, std::ptr::null(), std::ptr::null_mut()).is_null());
    assert_eq!(m.load_names.borrow().len(), before);

    // FS не нашёл файл: NULL и *pLength = 0 (дефолт шлюза / FS_LoadFile fail-путь)
    let m2 = MockEngine::default();
    len = 77;
    assert!(COM_LoadFile_with(&m2, f.as_ptr(), 5, &mut len).is_null() && len == 0);
}

#[test]
fn cvar_and_cmd_real() {
    let cv: *mut cvar_t = Box::leak(Box::new(cvar_t::default()));
    let found: *mut cvar_t = Box::leak(Box::new(cvar_t::default()));
    let mut m = MockEngine::default();
    m.cvar_ptr = cv;
    m.find_ptr = found;
    let name = cs("my_cvar");
    let val = cs("42");
    assert_eq!(pfnCvar_RegisterVariable_with(&m, name.as_ptr(), val.as_ptr(), 3), cv);
    let gets = m.cvar_gets.borrow();
    assert_eq!(
        gets.as_slice(),
        &[(Some(b"my_cvar".to_vec()), Some(b"42".to_vec()), 3 | CVAR_CLIENTDLL, b"client cvar".to_vec())]
    );
    drop(gets);
    assert_eq!(CVAR_CLIENTDLL, 16);

    assert_eq!(pfnCVarGetPointer_with(&m, name.as_ptr()), found);
    assert_eq!(m.find_names.borrow().as_slice(), &[Some(b"my_cvar".to_vec())]);

    // NULL-имя пробрасывается шлюзу как None (Cvar_Get сам гвардит в настоящем движке)
    let m2 = MockEngine::default();
    assert!(pfnCVarGetPointer_with(&m2, std::ptr::null()).is_null());

    // команды: NULL/пустое -> 0 без шлюза; валидное -> 1 + запись (func None легитимен по C NOTE)
    assert_eq!(pfnAddClientCommand_with(&m, std::ptr::null(), None), 0);
    let empty = cs("");
    assert_eq!(pfnAddClientCommand_with(&m, empty.as_ptr(), None), 0);
    assert!(m.cmds.borrow().is_empty());
    let cmd = cs("+jump");
    assert_eq!(pfnAddClientCommand_with(&m, cmd.as_ptr(), None), 1);
    assert_eq!(m.cmds.borrow().as_slice(), &[b"+jump".to_vec()]);
}

#[test]
fn con_printf_gates_real() {
    let fmt = cs("hello %s %i plain");
    for (dev, con_prints, d_prints) in [(0, false, false), (1, true, true), (2, true, true), (-1, false, false)] {
        let mut m = MockEngine::default();
        m.developer = dev;
        Con_Printf_with(&m, fmt.as_ptr());
        Con_DPrintf_with(&m, fmt.as_ptr());
        assert_eq!(!m.sys_prints.borrow().is_empty(), con_prints, "Con_Printf dev={dev}");
        assert_eq!(m.sys_prints.borrow().len(), (con_prints as usize) + (d_prints as usize), "dev={dev}");
        if con_prints {
            // varargs в сохранённой сигнатуре нет: текст уходит как есть
            assert_eq!(m.sys_prints.borrow()[0], b"hello %s %i plain");
        }
    }
    // Q_vsnprintf в char[16384]: обрезка до 16383
    let long = CString::new(vec![b'a'; 20000]).unwrap();
    let mut m = MockEngine::default();
    m.developer = 1;
    Con_Printf_with(&m, long.as_ptr());
    assert_eq!(m.sys_prints.borrow()[0].len(), CON_PRINTF_BUFFER_SIZE - 1);
    // NULL-формат: C крашился бы в vsnprintf — здесь no-op печать пустого
    Con_Printf_with(&m, std::ptr::null());
    assert_eq!(m.sys_prints.borrow()[1], b"");
}

#[test]
fn compare_file_time_real() {
    assert_eq!(host_compare_file_time(-5, 3), -1);
    assert_eq!(host_compare_file_time(3, 3), 0);
    assert_eq!(host_compare_file_time(5, 3), 1);

    let mut m = MockEngine::default();
    m.file_times = vec![(b"old".to_vec(), 100), (b"new".to_vec(), 200)];
    let old = cs("old");
    let new = cs("new");
    let miss = cs("missing");
    let mut cmp: c_int = 99;
    assert_eq!(COM_CompareFileTime_with(&m, old.as_ptr(), new.as_ptr(), &mut cmp), 1);
    assert_eq!(cmp, -1);
    assert_eq!(COM_CompareFileTime_with(&m, new.as_ptr(), old.as_ptr(), &mut cmp), 1);
    assert_eq!(cmp, 1);
    assert_eq!(COM_CompareFileTime_with(&m, old.as_ptr(), old.as_ptr(), &mut cmp), 1);
    assert_eq!(cmp, 0);
    // один файл отсутствует -> 0, iCompare сброшен в 0 (был 0 после прошлого, ставим 99)
    cmp = 99;
    assert_eq!(COM_CompareFileTime_with(&m, miss.as_ptr(), old.as_ptr(), &mut cmp), 0);
    assert_eq!(cmp, 0);
    // NULL-имя -> 0 без FS-вызовов; NULL iCompare при валидной паре -> 1 без падений
    cmp = 99;
    assert_eq!(COM_CompareFileTime_with(&m, std::ptr::null(), old.as_ptr(), &mut cmp), 0);
    assert_eq!(cmp, 0);
    assert_eq!(COM_CompareFileTime_with(&m, old.as_ptr(), new.as_ptr(), std::ptr::null_mut()), 1);
}

#[test]
fn game_dir_and_sequence_real() {
    let mut m = MockEngine::default();
    m.game_folder = Some(b"valve".to_vec());
    m.seq_ptr = 0x1234usize as *mut c_void;
    let mut out = [0 as c_char; 64];
    pfnGetGameDir_with(&m, out.as_mut_ptr());
    assert_eq!(out_bytes(&out), b"valve");
    // GI недоступен (None): буфер не тронут
    let m2 = MockEngine::default();
    let mut out2 = [b'X' as c_char; 8];
    pfnGetGameDir_with(&m2, out2.as_mut_ptr());
    assert!(out2.iter().all(|&c| c == 'X' as c_char));
    pfnGetGameDir_with(&m, std::ptr::null_mut()); // no-op

    let f = cs("sounds.txt");
    let e = cs("entry1");
    assert_eq!(pfnSequenceGet_with(&m, f.as_ptr(), e.as_ptr()), m.seq_ptr);
    assert_eq!(
        m.msgs.borrow().as_slice(),
        &[b"Sequence_Get: file sounds.txt, entry entry1\n".to_vec()]
    );
    assert_eq!(
        m.seq_gets.borrow().as_slice(),
        &[(Some(b"sounds.txt".to_vec()), Some(b"entry1".to_vec()))]
    );
    // NULL-имена: в Msg — glibc "(null)"
    let _ = pfnSequenceGet_with(&m, std::ptr::null(), std::ptr::null());
    assert_eq!(
        m.msgs.borrow()[1],
        b"Sequence_Get: file (null), entry (null)\n"
    );

    let g = cs("groupA");
    let mut picked: c_int = 0;
    assert_eq!(pfnSequencePickSentence_with(&m, g.as_ptr(), 2, &mut picked), m.seq_ptr);
    assert_eq!(picked, 7); // шлюз записал — указатель проброшен как в C
    assert_eq!(
        m.msgs.borrow()[2],
        b"Sequence_PickSentence: group groupA, pickMethod 2\n"
    );
    assert_eq!(
        m.seq_picks.borrow().as_slice(),
        &[(Some(b"groupA".to_vec()), 2)]
    );
}

#[test]
fn legacy_guards_and_engine_registration() {
    // legacy-гварды не зависят от backend (NULL/пустой вход отклоняется до шлюза)
    assert_eq!(COM_FileSize(std::ptr::null()), 0);
    assert_eq!(pfnAddClientCommand(std::ptr::null(), None), 0);
    assert!(COM_LoadFileForMe(std::ptr::null(), std::ptr::null_mut()).is_null());
    let mut cmp = 99;
    assert_eq!(COM_CompareFileTime(std::ptr::null(), std::ptr::null(), &mut cmp), 0);
    assert_eq!(cmp, 0);
    let mut out = [0 as c_char; 8];
    assert_eq!(COM_ExpandFilename(std::ptr::null(), out.as_mut_ptr(), 8), 0);
    pfnGetGameDir(std::ptr::null_mut());
    Con_Printf(cs("quiet").as_ptr()); // developer=0 у дефолта: молча

    // регистрация настоящего движка для legacy-сигнатур
    let mut m = MockEngine::default();
    m.file_sizes.push((b"a.txt".to_vec(), 4242));
    let m_static: &'static MockEngine = Box::leak(Box::new(m));
    set_common_engine(m_static);
    let a = cs("a.txt");
    assert_eq!(COM_FileSize(a.as_ptr()), 4242);
    clear_common_engine();
    assert_eq!(COM_FileSize(a.as_ptr()), 0);
}

// ================= RUNTIME: RealCommonEngine (W2-B043/B039/B045/B057) =================

fn cstr_of(p: *const c_char) -> Vec<u8> {
    assert!(!p.is_null());
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < 8192 {
        let b = unsafe { *p.add(i) };
        if b == 0 {
            break;
        }
        out.push(b as u8);
        i += 1;
    }
    out
}

fn uniq_tmpdir(tag: &str) -> std::path::PathBuf {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static CTR: AtomicUsize = AtomicUsize::new(0);
    let n = CTR.fetch_add(1, Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!(
        "w2b040-rt-{tag}-{}-{n}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn real_engine_cvar_cmd_roundtrip() {
    let e = RealCommonEngine::new();
    // register через trait-путь pfnCvar_RegisterVariable -> W2-B043 CvarSystem::get
    let name = cs("rt_cvar");
    let val = cs("42");
    let ptr = pfnCvar_RegisterVariable_with(&e, name.as_ptr(), val.as_ptr(), 0);
    assert!(!ptr.is_null());
    let cv = unsafe { &*ptr };
    assert_eq!(cstr_of(cv.name), b"rt_cvar");
    assert_eq!(cstr_of(cv.string), b"42");
    assert_ne!(cv.flags & CVAR_CLIENTDLL, 0);
    assert_eq!(cv.value, 42.0);
    // read back: find возвращает тот же стабильный указатель, значение то же
    let found = pfnCVarGetPointer_with(&e, name.as_ptr());
    assert_eq!(found, ptr);
    assert_eq!(e.cvar_variable_string("rt_cvar"), "42");
    // повторная регистрация существующей: W2-B043 не меняет строку (только reset/flags)
    let val2 = cs("99");
    let ptr2 = pfnCvar_RegisterVariable_with(&e, name.as_ptr(), val2.as_ptr(), 0);
    assert_eq!(ptr2, ptr);
    assert_eq!(e.cvar_variable_string("rt_cvar"), "42");
    // отсутствующая / NULL
    let miss = cs("no_such_cvar_rt");
    assert!(pfnCVarGetPointer_with(&e, miss.as_ptr()).is_null());
    assert!(pfnCVarGetPointer_with(&e, std::ptr::null()).is_null());

    // команды -> W2-B039 CmdSystem
    let cmd = cs("+rtjump");
    assert_eq!(pfnAddClientCommand_with(&e, cmd.as_ptr(), None), 1);
    assert!(e.cmd_exists("+rtjump"));
    assert!(!e.cmd_exists("+no_such_rt"));
    // конфликт cvar<->command: Cvar_Get отклоняет имя существующей команды -> NULL
    let clash = cs("+rtjump");
    assert!(pfnCvar_RegisterVariable_with(&e, clash.as_ptr(), val.as_ptr(), 0).is_null());
}

#[test]
fn real_engine_filesystem_load_and_expand() {
    let dir = uniq_tmpdir("fs");
    std::fs::write(dir.join("hello.txt"), b"hello-real").unwrap();
    let dir_str = dir.to_string_lossy().into_owned();
    let e = RealCommonEngine::new()
        .with_developer(1)
        .with_root_dir(dir_str.as_bytes().to_vec())
        .with_game_folder(Some(b"valve".to_vec()));
    // search path через COM_AddAppDirectoryToSearchPath (добавляет '/')
    let base = cs(&dir_str);
    let app = cs("xash");
    COM_AddAppDirectoryToSearchPath_with(&e, base.as_ptr(), app.as_ptr());

    let f = cs("hello.txt");
    assert_eq!(COM_FileSize_with(&e, f.as_ptr()), 10);
    let miss = cs("missing.txt");
    assert_eq!(COM_FileSize_with(&e, miss.as_ptr()), 0);

    // load через W2-B045 Filesystem + реальный mem_free реестр
    let mut len: c_int = -1;
    let p = COM_LoadFile_with(&e, f.as_ptr(), 5, &mut len);
    assert!(!p.is_null());
    assert_eq!(len, 10);
    let got = unsafe { std::slice::from_raw_parts(p, 11) };
    assert_eq!(&got[..10], b"hello-real");
    assert_eq!(got[10], 0);
    COM_FreeFile(p as *mut c_void);

    // expand: rootdir + "/" + disk_path (disk_path = dir + "/" + hello.txt)
    let mut out = [0 as c_char; 1024];
    assert_eq!(COM_ExpandFilename_with(&e, f.as_ptr(), out.as_mut_ptr(), 1024), 1);
    let expanded = out_bytes(&out);
    assert!(expanded.starts_with(dir_str.as_bytes()), "{expanded:?}");
    assert!(expanded.ends_with(b"/hello.txt"), "{expanded:?}");

    // gamefolder из конструктора движка
    let mut gd = [0 as c_char; 64];
    pfnGetGameDir_with(&e, gd.as_mut_ptr());
    assert_eq!(out_bytes(&gd), b"valve");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn real_engine_compare_file_time_sanity() {
    let dir = uniq_tmpdir("time");
    let a = dir.join("a.txt");
    let b = dir.join("b.txt");
    std::fs::write(&a, b"a").unwrap();
    std::fs::write(&b, b"b").unwrap();
    // детерминированные mtime через GNU touch (Linux, headless)
    for (path, ts) in [(&a, "@1000000000"), (&b, "@2000000000")] {
        let st = std::process::Command::new("touch")
            .args(["-d", ts])
            .arg(path)
            .status()
            .expect("touch");
        assert!(st.success());
    }
    let e = RealCommonEngine::new();
    let base = cs(&dir.to_string_lossy());
    let app = cs("x");
    COM_AddAppDirectoryToSearchPath_with(&e, base.as_ptr(), app.as_ptr());

    let fa = cs("a.txt");
    let fb = cs("b.txt");
    let miss = cs("missing.txt");
    let mut cmp: c_int = 99;
    assert_eq!(COM_CompareFileTime_with(&e, fa.as_ptr(), fb.as_ptr(), &mut cmp), 1);
    assert_eq!(cmp, -1);
    assert_eq!(COM_CompareFileTime_with(&e, fb.as_ptr(), fa.as_ptr(), &mut cmp), 1);
    assert_eq!(cmp, 1);
    assert_eq!(COM_CompareFileTime_with(&e, fa.as_ptr(), fa.as_ptr(), &mut cmp), 1);
    assert_eq!(cmp, 0);
    cmp = 99;
    assert_eq!(COM_CompareFileTime_with(&e, miss.as_ptr(), fa.as_ptr(), &mut cmp), 0);
    assert_eq!(cmp, 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn real_engine_developer_gate_and_prints() {
    // гейт — в Con_Printf_with/Con_DPrintf_with поверх e.developer();
    // сами sys_print/msg/msg_dev/sys_break пишут в stdout/stderr и не паникуют.
    let quiet = RealCommonEngine::new();
    assert_eq!(quiet.developer(), 0);
    Con_Printf_with(&quiet, cs("must-not-print").as_ptr());
    Con_DPrintf_with(&quiet, cs("must-not-print").as_ptr());
    let loud = RealCommonEngine::new().with_developer(2);
    assert_eq!(loud.developer(), 2);
    Con_Printf_with(&loud, cs("rt loud line\n").as_ptr());
    loud.sys_print(b"rt sys_print\n");
    loud.msg(b"rt msg\n");
    loud.msg_dev(D_ERROR, b"rt msg_dev\n");
    loud.sys_break(b"rt sys_break\n");
    // root/gamefolder по умолчанию пусты (нейтральные поля конструктора)
    assert!(quiet.root_dir().is_empty());
    assert!(quiet.game_folder().is_none());
}
