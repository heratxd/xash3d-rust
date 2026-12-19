# W2-B045

PASS 1 порт. Центральный cargo test: PASS (10 passed, 0 failed) — BATCH_TEST_REPORT2.md.

Порт `engine/common/filesystem.c` + `filesystem.h` (+ `fs_int.h`, `wadfile.h`) — W2-B045, PASS 1.  Ядро VFS: search paths, PAK (PACK) и WAD2/WAD3 парсеры (байтовые форматы little-endian точно как в C), open/read/write/seek/tell/eof/ungetc, listdir/search, nasty-path проверки. Хост-файлы — `std::fs`. Компрессия (bz2) и HPAK-ресурсы в исходнике отсут

## API
- pub fn: 88 — add_file_to_pack, add_file_to_wad, add_game_directory, add_game_hierarchy, add_pack_from_bytes, add_pack_fullpath, add_plain_path, add_wad_from_bytes, add_wad_fullpath, allow_direct_paths, check_for_crypt, check_nasty_path, clear_search_path, close, code, create_path, create_wad_file, decompress_bz2, default_extension, delete, eof, eq_case, extract_file_path, file_base, file_copy, file_exists, file_extension, file_length, file_size, file_time, file_without_path, find, find_file, find_library, find_lump
- pub типов: 23 — DllUser, DlumpInfo, DpackFile, DpackHeader, DwadInfo, Filesystem, FindResult, FsFile, FsOffset, GameEntry, GameInfo, HpakHeader, Pack, PackFile, Pak, PakLoadError, PakSource, ResourceStub, SearchPath, WFile, WadError, WadFile, WadSource
- pub const: 58
- todo!() в коде: 0

NEEDS: dedup локальных типов с остальными батчами при интеграции (помечены в коде); движковые зависимости — за трейтами.
