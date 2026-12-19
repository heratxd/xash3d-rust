use std::ffi::{c_char, c_int, c_void};
use std::mem::{offset_of, size_of};

use w2_b003::*;

#[test]
fn api_version_and_export_name() {
    assert_eq!(FS_API_VERSION, 1);
    assert_eq!(FS_API_EXPORT, "FS_GetAPI");
    assert_eq!(FS_API_EXPORT_C, b"FS_GetAPI\0");
    assert_eq!(FS_API_EXPORT_C.len(), 10);
}

#[test]
fn filesystem_flags_exact_values() {
    assert_eq!(FS_STATIC_PATH, 1 << 0);
    assert_eq!(FS_NOWRITE_PATH, 1 << 1);
    assert_eq!(FS_GAMEDIR_PATH, 1 << 2);
    assert_eq!(FS_CUSTOM_PATH, 1 << 3);
    assert_eq!(FS_GAMERODIR_PATH, 1 << 4);
    assert_eq!(
        FS_GAMEDIRONLY_SEARCH_FLAGS,
        FS_GAMEDIR_PATH | FS_CUSTOM_PATH | FS_GAMERODIR_PATH
    );
    assert_eq!(FS_GAMEDIRONLY_SEARCH_FLAGS, 0b1_1100);
    // Флаги не пересекаются и не включают статичный/nowrite.
    assert_eq!(
        FS_GAMEDIRONLY_SEARCH_FLAGS & (FS_STATIC_PATH | FS_NOWRITE_PATH),
        0
    );
}

#[test]
fn dedup_primitive_types() {
    // qboolean — int (0/1), fs_offset_t — off_t (long).
    let f: qboolean = 0;
    let t: qboolean = 1;
    assert_ne!(f, t);
    assert_eq!(size_of::<qboolean>(), size_of::<c_int>());
    assert_eq!(size_of::<fs_offset_t>(), size_of::<std::os::raw::c_long>());
    assert_eq!(PATH_MAX, 4096);
    // va_list — один указатель.
    assert_eq!(size_of::<va_list>(), size_of::<*mut c_void>());
}

#[cfg(target_pointer_width = "64")]
#[test]
fn search_t_layout() {
    assert_eq!(offset_of!(search_t, numfilenames), 0);
    assert_eq!(offset_of!(search_t, filenames), 8);
    assert_eq!(offset_of!(search_t, filenamesbuffer), 16);
    assert_eq!(size_of::<search_t>(), 24);
    assert_eq!(size_of::<fs_offset_t>(), 8);
}

#[cfg(target_pointer_width = "64")]
#[test]
fn searchpath_layout() {
    assert_eq!(offset_of!(searchpath_s, filename), 0);
    assert_eq!(offset_of!(searchpath_s, pack), PATH_MAX);
    assert_eq!(offset_of!(searchpath_s, wad), PATH_MAX + 8);
    assert_eq!(offset_of!(searchpath_s, flags), PATH_MAX + 16);
    assert_eq!(offset_of!(searchpath_s, next), PATH_MAX + 24);
    assert_eq!(size_of::<searchpath_s>(), PATH_MAX + 32);
    assert_eq!(size_of::<searchpath_t>(), size_of::<searchpath_t>());
}

#[cfg(target_pointer_width = "64")]
#[test]
fn fs_api_layout_field_by_field() {
    assert_eq!(offset_of!(fs_api_t, version), 0);
    assert_eq!(offset_of!(fs_api_t, FS_Open), 8);
    assert_eq!(offset_of!(fs_api_t, FS_Close), 16);
    assert_eq!(offset_of!(fs_api_t, FS_Tell), 24);
    assert_eq!(offset_of!(fs_api_t, FS_Seek), 32);
    assert_eq!(offset_of!(fs_api_t, FS_Read), 40);
    assert_eq!(offset_of!(fs_api_t, FS_Write), 48);
    assert_eq!(offset_of!(fs_api_t, FS_VPrintf), 56);
    assert_eq!(offset_of!(fs_api_t, FS_Getc), 64);
    assert_eq!(offset_of!(fs_api_t, FS_Eof), 72);
    assert_eq!(offset_of!(fs_api_t, FS_CreatePath), 80);
    assert_eq!(offset_of!(fs_api_t, FS_AddGameDirectory), 88);
    assert_eq!(offset_of!(fs_api_t, FS_Search), 96);
    assert_eq!(offset_of!(fs_api_t, FS_FileSize), 104);
    assert_eq!(offset_of!(fs_api_t, FS_FileTime), 112);
    assert_eq!(offset_of!(fs_api_t, FS_GetDiskPath), 120);
    assert_eq!(offset_of!(fs_api_t, FS_FindFile), 128);
    assert_eq!(offset_of!(fs_api_t, FS_GetSearchPaths), 136);
    assert_eq!(offset_of!(fs_api_t, FS_AddPack_Fullpath), 144);
    assert_eq!(offset_of!(fs_api_t, Msg), 152);
    assert_eq!(offset_of!(fs_api_t, _Mem_Alloc), 160);
    assert_eq!(offset_of!(fs_api_t, _Mem_Free), 168);
    // 1 int + 4 padding + 21 указатель на функцию * 8 байт.
    assert_eq!(size_of::<fs_api_t>(), 176);
}

#[test]
fn default_table_is_empty() {
    let api = fs_api_t::default();
    assert_eq!(api.version, 0);
    assert!(api.FS_Open.is_none());
    assert!(api.FS_Close.is_none());
    assert!(api.Msg.is_none());
    assert!(api._Mem_Alloc.is_none());
    assert!(api._Mem_Free.is_none());
}

unsafe extern "C" fn fake_close(_file: *mut file_t) -> c_int {
    0
}

unsafe extern "C" fn fake_seek(_file: *mut file_t, offset: fs_offset_t, whence: c_int) -> c_int {
    // Эмулируем проверку: возвращаем whence + offset как маркер.
    (whence as fs_offset_t + offset) as c_int
}

unsafe extern "C" fn fake_msg_simple(_fmt: *const c_char) {}

unsafe extern "C" fn fake_get_api(api: *mut fs_api_t) -> c_int {
    assert!(!api.is_null());
    (*api).version = FS_API_VERSION;
    0
}

#[test]
fn table_can_be_filled_and_called() {
    let mut api = fs_api_t::default();
    api.FS_Close = Some(fake_close);
    api.FS_Seek = Some(fake_seek);
    // Определение вариадической C-функции в Rust нестабильно, поэтому
    // проверяем только совместимость типа: приводим обычную функцию к
    // PFN_Msg. Реальный Msg приходит с C-стороны движка; через вариадический
    // указатель в тесте НЕ вызываем.
    let msg: PFN_Msg =
        unsafe { std::mem::transmute(fake_msg_simple as unsafe extern "C" fn(*const c_char)) };
    api.Msg = Some(msg);
    assert!(api.Msg.is_some());
    let get_api: pfnFS_GetAPI = fake_get_api;
    assert_eq!(unsafe { get_api(&mut api) }, 0);
    assert_eq!(api.version, FS_API_VERSION);

    // SAFETY: fake_close/fake_seek не разыменовывают указатель файла.
    let rc = unsafe { api.FS_Close.unwrap()(std::ptr::null_mut()) };
    assert_eq!(rc, 0);
    let rc = unsafe { api.FS_Seek.unwrap()(std::ptr::null_mut(), 40, 2) };
    assert_eq!(rc, 42);
}

#[test]
fn searchpath_default_and_opaque() {
    let sp = searchpath_t::default();
    assert!(sp.pack.is_null());
    assert!(sp.wad.is_null());
    assert!(sp.next.is_null());
    assert_eq!(sp.flags, 0);
    assert_eq!(sp.filename.len(), PATH_MAX);
    assert!(sp.filename.iter().all(|&c| c == 0));

    let st = search_t::default();
    assert_eq!(st.numfilenames, 0);
    assert!(st.filenames.is_null());
    assert!(st.filenamesbuffer.is_null());

    // Opaque-типы — нулеразмерные заглушки до dedup с filesystem.h.
    assert_eq!(size_of::<file_t>(), 0);
    assert_eq!(size_of::<pack_t>(), 0);
    assert_eq!(size_of::<wfile_t>(), 0);
}
