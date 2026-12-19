//! Port of `xash3d/engine/common/con_utils.c` (console helpers, 1565 lines).
//!
//! Pure logic is implemented for real: tab-completion state machine,
//! filename-list completion shells, BSP header/lump selection, entity-text
//! parsing for map titles, config-writing line formats, `Com_EscapeCommand`.
//! Everything engine-bound (filesystem, cmd/cvar registries, host state)
//! goes through the local [`ConEngine`] trait; its default method bodies are
//! empty stubs (marked `dedup`) to be replaced by the real engine impl
//! during central dedup. Original C callbacks (`Cmd_LookupCmds` /
//! `Cvar_LookupVars` with function pointers) are replaced by owned entry
//! lists returned from the trait.

#![forbid(unsafe_code)]

// ---------------------------------------------------------------------------
// Constants (from common.h / crtlib.h / bspfile.h)
// ---------------------------------------------------------------------------

/// `CON_MAXCMDS` — auto-complete intermediate list capacity.
pub const CON_MAXCMDS: usize = 4096;
/// `MAX_STRING` (common.h).
pub const MAX_STRING: usize = 256;
/// `MAX_SYSPATH` (common.h, `PATH_MAX` on Linux).
pub const MAX_SYSPATH: usize = 4096;
/// `MAX_MODS` (common.h).
pub const MAX_MODS: usize = 512;
/// `CS_SIZE` (common.h) — config-string size used for `.ent` filenames.
pub const CS_SIZE: usize = 64;

/// `CVAR_ARCHIVE` (crtlib.h, BIT(0)).
pub const CVAR_ARCHIVE: u32 = 1 << 0;
/// `CVAR_SERVERNOTIFY` (crtlib.h, BIT(2)).
pub const CVAR_SERVERNOTIFY: u32 = 1 << 2;
/// `CVAR_RENDERINFO` (crtlib.h, BIT(12)).
pub const CVAR_RENDERINFO: u32 = 1 << 12;
/// `CVAR_GLCONFIG` (crtlib.h, BIT(19)).
pub const CVAR_GLCONFIG: u32 = 1 << 19;

/// `Q1BSP_VERSION`.
pub const Q1BSP_VERSION: i32 = 29;
/// `HLBSP_VERSION`.
pub const HLBSP_VERSION: i32 = 30;
/// `XTBSP_VERSION`.
pub const XTBSP_VERSION: i32 = 31;
/// `LUMP_ENTITIES`.
pub const LUMP_ENTITIES: usize = 0;
/// `LUMP_PLANES`.
pub const LUMP_PLANES: usize = 1;
/// `IDEXTRAHEADER` — little-endian `"XASH"`.
pub const IDEXTRAHEADER: i32 = (('H' as i32) << 24) + (('S' as i32) << 16) + (('A' as i32) << 8) + ('X' as i32);
/// `EXTRA_VERSION`.
pub const EXTRA_VERSION: i32 = 2;
/// `HEADER_LUMPS`.
pub const HEADER_LUMPS: usize = 15;
/// `HEADER_LUMPS_31`.
pub const HEADER_LUMPS_31: usize = 17;
/// sizeof `dheader_t` = 4 + 15 * sizeof(`dlump_t`).
pub const SIZEOF_DHEADER: usize = 4 + HEADER_LUMPS * 8;
/// sizeof `dheader31_t` = 4 + 17 * sizeof(`dlump_t`).
pub const SIZEOF_DHEADER31: usize = 4 + HEADER_LUMPS_31 * 8;
/// sizeof `dplane_t` (vec3 + float + int).
pub const SIZEOF_DPLANE: usize = 20;

/// `TIME_YEAR_ONLY` (crtlib.h timestamp modes).
pub const TIME_YEAR_ONLY: u32 = 4;

/// `D_NOTE` level name passed to `MsgDev` (dedup: real level enum).
pub const D_NOTE: &str = "note";
/// `D_ERROR` level name passed to `MsgDev` (dedup: real level enum).
pub const D_ERROR: &str = "error";
/// `at_error` level name used by `DBG_AssertFunction` (dedup).
pub const AT_ERROR: &str = "at_error";

// ---------------------------------------------------------------------------
// Minimal engine types (dedup)
// ---------------------------------------------------------------------------

/// Port of `field_t` (common.h). `buffer` is `string` = `char[MAX_STRING]`
/// in C; Rust `String` grows instead of the C fixed buffer (see SUMMARY).
#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    pub buffer: String,
    pub cursor: i32,
    pub scroll: i32,
    pub width_in_chars: i32,
}

impl Default for Field {
    fn default() -> Self {
        Field { buffer: String::new(), cursor: 0, scroll: 0, width_in_chars: 0 }
    }
}

/// Opaque `file_t*` handle (dedup).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileHandle(pub u64);

// ---------------------------------------------------------------------------
// Engine trait (dedup) — all console/cvar/filesystem/host deps of the file.
// Default bodies are stubs: empty / false / None. The central build must
// supply the real impl; several ported functions are fully driven through it.
// ---------------------------------------------------------------------------

pub trait ConEngine {
    /// `Msg(...)`.
    fn msg(&mut self, _text: &str) {}
    /// `MsgDev(level, ...)`.
    fn msg_dev(&mut self, _level: &str, _text: &str) {}
    /// `Cmd_TokenizeString(s)`.
    fn tokenize(&mut self, _s: &str) {}
    /// `Cmd_Argc()`.
    fn argc(&self) -> usize {
        0
    }
    /// `Cmd_Argv(i)` (owned copy to avoid borrow fights).
    fn argv(&self, _i: usize) -> String {
        String::new()
    }
    /// `Cmd_LookupCmds` as owned `(name, description)` entries.
    fn cmd_entries(&self) -> Vec<(String, String)> {
        Vec::new()
    }
    /// `Cvar_LookupVars(flags, ...)` as owned `(name, string, desc)` entries.
    fn cvar_entries(&self, _flags: u32) -> Vec<(String, String, String)> {
        Vec::new()
    }
    /// `Cvar_VariableInteger(name)`.
    fn cvar_integer(&self, _name: &str) -> i32 {
        0
    }
    /// `Cmd_Exists(name)`.
    fn cmd_exists(&self, _name: &str) -> bool {
        false
    }
    /// `SI.games[i]->gamefolder` list.
    fn game_folders(&self) -> Vec<String> {
        Vec::new()
    }
    /// `clgame.itemspath` (empty when not in game / dedicated build).
    fn items_path(&self) -> String {
        String::new()
    }
    /// `GI->mp_entity` (player-start classname).
    fn mp_entity(&self) -> String {
        String::new()
    }
    /// `con_gamemaps->integer`.
    fn gamemaps_integer(&self) -> i32 {
        0
    }
    /// `FS_Search(pattern, caseinsensitive, gamedironly)` -> filenames.
    fn fs_search(&self, _pattern: &str, _case_insensitive: bool, _gamedir_only: bool) -> Option<Vec<String>> {
        None
    }
    /// Whole-file load (`FS_Open`+`FS_Read` / `FS_LoadFile`); dedup over both.
    fn fs_load_bytes(&self, _path: &str, _gamedir_only: bool) -> Option<Vec<u8>> {
        None
    }
    /// `FS_FileSize(path, gamedironly)`.
    fn fs_file_size(&self, _path: &str, _gamedir_only: bool) -> i64 {
        0
    }
    /// `FS_WriteFile(path, buffer, len)`.
    fn fs_write_file(&self, _path: &str, _bytes: &[u8]) -> bool {
        false
    }
    /// `FS_Open(path, "w", gamedironly)`.
    fn fs_open_write(&mut self, _path: &str, _gamedir_only: bool) -> Option<FileHandle> {
        None
    }
    /// `FS_Printf(f, ...)` -> chars written.
    fn fs_printf(&mut self, _f: &FileHandle, _text: &str) -> usize {
        0
    }
    /// `FS_Close(f)`.
    fn fs_close(&mut self, _f: FileHandle) {}
    /// `FS_Delete(path)`.
    fn fs_delete(&mut self, _path: &str) {}
    /// `FS_Rename(from, to)`.
    fn fs_rename(&mut self, _from: &str, _to: &str) {}
    /// `FS_FileExists(path, gamedironly)`.
    fn fs_file_exists(&self, _path: &str, _gamedir_only: bool) -> bool {
        false
    }
    /// `FS_AllowDirectPaths(allow)`.
    fn fs_allow_direct_paths(&mut self, _allow: bool) {}
    /// `Sys_CheckParm(name)`.
    fn sys_check_parm(&self, _name: &str) -> bool {
        false
    }
    /// `Q_timestamp(mode)`.
    fn timestamp(&self, _mode: u32) -> String {
        String::new()
    }
    /// `clgame.hInstance != NULL`.
    fn client_loaded(&self) -> bool {
        false
    }
    /// `cls.initialized`.
    fn cls_initialized(&self) -> bool {
        false
    }
    /// `cls.keybind_changed`.
    fn keybind_changed(&self) -> bool {
        false
    }
    /// `clgame.dllFuncs.KB_Find(name)` state bit 0 (`mlook`/`jlook` down).
    fn kb_button_down(&self, _name: &str) -> Option<bool> {
        None
    }
    /// `Key_WriteBindings(f)`.
    fn key_write_bindings(&mut self, _f: &FileHandle) {}
    /// `SV_InitGameProgs()`.
    fn sv_init_game_progs(&mut self) {}
    /// `CSCR_WriteGameCVars(f, file)`.
    fn cscr_write_game_cvars(&mut self, _f: &FileHandle, _file: &str) {}
    /// `NET_SaveMasters()`.
    fn net_save_masters(&mut self) {}
    /// `Host_IsDedicated()`.
    fn host_is_dedicated(&self) -> bool {
        false
    }
}

// ---------------------------------------------------------------------------
// Small string helpers (ports of Q_stricmp / Q_strnicmp / Q_tolower usage)
// ---------------------------------------------------------------------------

fn lower(s: &str) -> String {
    s.chars().map(|c| c.to_ascii_lowercase()).collect()
}

/// `Q_stricmp(a, b) == 0` for ASCII.
pub fn eq_ci(a: &str, b: &str) -> bool {
    lower(a) == lower(b)
}

/// `Q_strnicmp(a, b, n) == 0`: first `n` chars case-insensitively equal.
/// Like C, a string shorter than `n` fails (hits the NUL terminator).
pub fn starts_with_ci(s: &str, prefix: &str) -> bool {
    if s.len() < prefix.len() {
        return false;
    }
    lower(&s[..prefix.len()]) == lower(prefix) && s.is_char_boundary(prefix.len())
}

/// Case-insensitive comparator mirroring `Con_SortCmds` (`Q_stricmp`).
pub fn cmp_ci(a: &str, b: &str) -> std::cmp::Ordering {
    lower(a).cmp(&lower(b))
}

/// Longest common prefix, case-insensitive comparison, chars taken from `a`
/// (mirrors the `shortestMatch` computation in `Con_CompleteCommand`).
pub fn common_prefix_ci(a: &str, b: &str) -> String {
    let mut out = String::new();
    for (ca, cb) in a.chars().zip(b.chars()) {
        if !ca.eq_ignore_ascii_case(&cb) {
            break;
        }
        out.push(ca);
    }
    out
}

/// `Q_strncpy(completed, matchbuf, length)` guarded by `length != 0` in C.
/// Byte truncation in C; char-wise here (ASCII assumption, see SUMMARY).
fn set_completed(completed: &mut String, value: &str, length: usize) {
    if length == 0 {
        return;
    }
    *completed = value.chars().take(length).collect();
}

/// The repeated tail of every `Cmd_Get*List`:
/// "cut shortestMatch to the amount common with s" — in C this writes `0`
/// at the first case-insensitive mismatch, which truncates the C string
/// there. Reproduced as truncate-at-first-mismatch.
pub fn cut_completed(completed: &mut String, matchbuf: &str) {
    let comp: Vec<char> = completed.chars().collect();
    let mat: Vec<char> = matchbuf.chars().collect();
    let mut idx = 0;
    while idx < comp.len() && idx < mat.len() && comp[idx].eq_ignore_ascii_case(&mat[idx]) {
        idx += 1;
    }
    if idx < comp.len() && idx < mat.len() {
        *completed = comp[..idx].iter().collect();
    }
}

// ---------------------------------------------------------------------------
// Pure path helpers (ports of FS_FileExtension / FS_FileBase /
// FS_MapFileBase / FS_StripExtension / FS_DefaultExtension; dedup against
// filesystem.c — see SUMMARY NEEDS)
// ---------------------------------------------------------------------------

/// `FS_FileExtension(path)` — suffix after last `.` in the last component,
/// without the dot; empty if none.
pub fn file_extension(path: &str) -> String {
    let base = path.rsplit(['/', '\\']).next().unwrap_or(path);
    match base.rfind('.') {
        Some(i) => base[i + 1..].to_string(),
        None => String::new(),
    }
}

/// `FS_FileBase(path, out)` — basename without directory and extension.
pub fn file_base(path: &str) -> String {
    let base = path.rsplit(['/', '\\']).next().unwrap_or(path);
    match base.rfind('.') {
        Some(i) => base[..i].to_string(),
        None => base.to_string(),
    }
}

/// `FS_MapFileBase(path, out)` — for search results this is the map name:
/// basename without extension (dedup: verify vs filesystem.c).
pub fn map_file_base(path: &str) -> String {
    file_base(path)
}

/// `FS_StripExtension(name)` in place.
pub fn strip_extension(name: &mut String) {
    let slash = name.rfind(['/', '\\']).map(|i| i + 1).unwrap_or(0);
    if let Some(dot) = name[slash..].rfind('.') {
        name.truncate(slash + dot);
    }
}

/// `FS_DefaultExtension(name, ext)` in place: append `ext` (with dot) when
/// the last component has no extension.
pub fn default_extension(name: &mut String, ext: &str) {
    let slash = name.rfind(['/', '\\']).map(|i| i + 1).unwrap_or(0);
    if !name[slash..].contains('.') {
        name.push_str(ext);
    }
}

// ---------------------------------------------------------------------------
// Autocomplete state (`static autocomlete_t con` in C; note the C typo)
// ---------------------------------------------------------------------------

#[derive(Debug, Default)]
pub struct AutoCompleter {
    /// `con.shortestMatch`.
    pub shortest_match: String,
    /// `con.completionString` (first token, leading `\`/`/` stripped).
    pub completion_string: String,
    /// `con.cmds[0..matchCount]` — owned copies instead of `char*` array.
    pub cmds: Vec<String>,
}

impl AutoCompleter {
    pub fn new() -> Self {
        Self::default()
    }

    /// `con.matchCount`.
    pub fn match_count(&self) -> usize {
        self.cmds.len()
    }

    /// `Con_AddCommandToList`: skip `@`-prefixed (system) entries, cap at
    /// `CON_MAXCMDS`, keep only case-insensitive prefix matches.
    pub fn add_to_list(&mut self, s: &str) {
        if s.starts_with('@') {
            return;
        }
        if self.cmds.len() >= CON_MAXCMDS {
            return;
        }
        if !starts_with_ci(s, &self.completion_string) {
            return;
        }
        self.cmds.push(s.to_string());
    }

    /// `Con_SortCmds` applied via `qsort` in C.
    pub fn sort_cmds(&mut self) {
        self.cmds.sort_by(|a, b| cmp_ci(a, b));
    }

    /// Common prefix of first and last sorted matches -> `shortestMatch`.
    /// Returns the computed value (also stored in the field).
    pub fn compute_shortest_match(&mut self) -> String {
        if self.cmds.is_empty() {
            self.shortest_match = String::new();
            return String::new();
        }
        let first = self.cmds[0].clone();
        let last = self.cmds[self.cmds.len() - 1].clone();
        self.shortest_match = common_prefix_ci(&first, &last);
        self.shortest_match.clone()
    }

    /// `Con_PrintMatches`: print `s` (with optional `^3"desc"`) when it
    /// starts with `shortestMatch` (case-insensitive).
    pub fn print_matches(&self, e: &mut impl ConEngine, s: &str, desc: Option<&str>) {
        if !starts_with_ci(s, &self.shortest_match) {
            return;
        }
        match desc {
            Some(m) if !m.is_empty() => e.msg(&format!("    {} ^3\"{}\"\n", s, m)),
            _ => e.msg(&format!("    {}\n", s)),
        }
    }

    /// Free the old match list (`Con_ClearAutoComplete` body).
    pub fn clear(&mut self) {
        self.cmds.clear();
    }
}

/// `Con_ClearAutoComplete()`.
pub fn con_clear_auto_complete(state: &mut AutoCompleter) {
    state.clear();
}

// ---------------------------------------------------------------------------
// Tab completion (`Con_CompleteCommand` / `Cmd_AutoComplete`)
// ---------------------------------------------------------------------------

/// `Cmd_CheckName(name)` against a given argv[0]: matches bare name or
/// `\name`.
pub fn cmd_check_name(argv0: &str, name: &str) -> bool {
    if eq_ci(argv0, name) {
        return true;
    }
    eq_ci(argv0, &format!("\\{}", name))
}

/// `ConcatRemaining(src, start)`: append the part of `src` after the first
/// occurrence of `start`; if `start` is not in `src`, re-append argv[1..]
/// space-separated, quoting arguments that contain a space.
pub fn concat_remaining(field_buffer: &mut String, src: &str, start: &str, argv: &[String]) {
    if let Some(pos) = src.find(start) {
        field_buffer.push_str(&src[pos + start.len()..]);
        return;
    }
    for arg in argv.iter().skip(1) {
        field_buffer.push(' ');
        let has_space = arg.contains(' ');
        if has_space {
            field_buffer.push('"');
        }
        field_buffer.push_str(arg);
        if has_space {
            field_buffer.push('"');
        }
    }
}

/// `Con_CompleteCommand(field)`: perform Tab expansion on `field`.
pub fn con_complete_command(e: &mut impl ConEngine, state: &mut AutoCompleter, field: &mut Field) {
    let temp_buffer = field.buffer.clone();

    e.tokenize(&temp_buffer.clone());
    let argc = e.argc();
    let argv0 = e.argv(0);

    let nextcmd = temp_buffer.chars().last() == Some(' ');
    let completion_string: String = argv0.trim_start_matches(['\\', '/']).to_string();
    state.completion_string = completion_string.clone();
    if completion_string.is_empty() {
        return;
    }

    state.clear();
    state.shortest_match = String::new();

    let cmd_names: Vec<String> = e.cmd_entries().into_iter().map(|(n, _)| n).collect();
    for name in &cmd_names {
        state.add_to_list(name);
    }
    let var_names: Vec<String> = e.cvar_entries(0).into_iter().map(|(n, _, _)| n).collect();
    for name in &var_names {
        state.add_to_list(name);
    }

    if state.cmds.is_empty() {
        return;
    }

    // Autocomplete second argument via the cmd_list[] dispatch table.
    if argc == 2 || (argc == 1 && nextcmd) {
        let mut result = false;
        let mut filename = String::new();
        for entry in CMD_LIST {
            if cmd_check_name(&argv0, entry.name) {
                let arg1 = e.argv(1);
                let (r, completed) = dispatch_completion(e, entry.kind, &arg1);
                result = r;
                filename = completed;
                break;
            }
        }
        if result {
            field.buffer = format!("{} {}", argv0, filename);
            field.cursor = field.buffer.len() as i32;
        }
        return;
    } else if argc >= 3 {
        // Disable autocomplete for all next args.
        return;
    }

    if state.match_count() == 1 {
        field.buffer = format!("\\{}", state.cmds[0]);
        if argc == 1 {
            field.buffer.push(' ');
        } else {
            let argv: Vec<String> = (0..argc).map(|i| e.argv(i)).collect();
            concat_remaining(&mut field.buffer, &temp_buffer, &completion_string, &argv);
        }
        field.cursor = field.buffer.len() as i32;
    } else {
        state.sort_cmds();
        let shortest = state.compute_shortest_match();
        field.buffer = format!("\\{}", shortest);
        field.cursor = field.buffer.len() as i32;
        let argv: Vec<String> = (0..argc).map(|i| e.argv(i)).collect();
        concat_remaining(&mut field.buffer, &temp_buffer, &completion_string, &argv);

        e.msg(&format!("]{}\n", field.buffer));

        let cmds = e.cmd_entries();
        for (name, desc) in &cmds {
            let d = if desc.is_empty() { None } else { Some(desc.as_str()) };
            state.print_matches(e, name, d);
        }
        let vars = e.cvar_entries(0);
        for (name, _, desc) in &vars {
            let d = if desc.is_empty() { None } else { Some(desc.as_str()) };
            state.print_matches(e, name, d);
        }
    }
}

/// `Cmd_AutoComplete(char*)`: complete in place; strips one leading
/// `\`/`/` and truncates to `MAX_STRING - 1` like the C `Q_strncpy`.
pub fn cmd_auto_complete(e: &mut impl ConEngine, state: &mut AutoCompleter, complete_string: &mut String) {
    if complete_string.is_empty() {
        return;
    }
    let mut input = Field {
        buffer: complete_string.chars().take(MAX_STRING - 1).collect(),
        cursor: 0,
        scroll: 0,
        width_in_chars: 0,
    };
    con_complete_command(e, state, &mut input);
    let stripped: &str = match input.buffer.chars().next() {
        Some('\\') | Some('/') => &input.buffer[1..],
        _ => &input.buffer,
    };
    *complete_string = stripped.chars().take(MAX_STRING - 1).collect();
}

// ---------------------------------------------------------------------------
// Generic list completion used by Cmd_Get*List / texture modes / CD / games
// ---------------------------------------------------------------------------

/// Shared shell of the `Cmd_Get*List` family: search, seed completion with
/// the first hit's display name, print matching hits (`%16s`), print the
/// `^3 N <label> found.` footer, then cut the completion to the common
/// prefix with the last match buffer.
#[allow(clippy::too_many_arguments)]
fn complete_search_list<F>(
    e: &mut impl ConEngine,
    pattern: &str,
    case_insensitive: bool,
    gamedir_only: bool,
    keep: &F,
    display: &dyn Fn(&str) -> String,
    print_raw: bool,
    label: &str,
    completed: &mut String,
    length: usize,
    files_cut: bool,
) -> bool
where
    F: Fn(&str) -> bool,
{
    let files = match e.fs_search(pattern, case_insensitive, gamedir_only) {
        Some(f) if !f.is_empty() => f,
        _ => return false,
    };

    let mut matchbuf = display(&files[0]);
    set_completed(completed, &matchbuf, length);
    if files.len() == 1 {
        return true;
    }

    let mut count = 0usize;
    for name in &files {
        if !keep(&file_extension(name)) {
            continue;
        }
        matchbuf = display(name);
        let shown = if print_raw { name.clone() } else { matchbuf.clone() };
        e.msg(&format!("{:>16}\n", shown));
        count += 1;
    }

    e.msg(&format!("\n^3 {} {} found.\n", count, label));

    if files_cut {
        cut_completed_files(completed, &matchbuf);
    } else {
        cut_completed(completed, &matchbuf);
    }
    true
}

/// The special cut loop of `Cmd_GetFilesList`: skips a leading `/` in both
/// strings (one per iteration) before comparing case-insensitively.
pub fn cut_completed_files(completed: &mut String, matchbuf: &str) {
    let comp: Vec<char> = completed.chars().collect();
    let mat: Vec<char> = matchbuf.chars().collect();
    let (mut mi, mut ci) = (0usize, 0usize);
    while mi < mat.len() {
        if mat[mi] == '/' {
            mi += 1;
        }
        if ci < comp.len() && comp[ci] == '/' {
            ci += 1;
        }
        if mi >= mat.len() || ci >= comp.len() {
            break;
        }
        if !mat[mi].eq_ignore_ascii_case(&comp[ci]) {
            *completed = comp[..ci].iter().collect();
            return;
        }
        mi += 1;
        ci += 1;
    }
}

/// Shared shell of `Cmd_GetTextureModes` / `Cmd_GetCdCommands` /
/// `Cmd_GetGamesList`: candidates are filtered by `*` wildcard or
/// case-insensitive prefix `s`.
pub fn complete_from_candidates<S: AsRef<str>>(
    e: &mut impl ConEngine,
    candidates: &[S],
    s: &str,
    completed: &mut String,
    length: usize,
    label: &str,
) -> bool {
    let wildcard = s.starts_with('*');
    let matched: Vec<String> = candidates
        .iter()
        .map(|c| c.as_ref().to_string())
        .filter(|c| wildcard || starts_with_ci(c, s))
        .collect();

    if matched.is_empty() {
        return false;
    }
    let mut matchbuf = matched[0].clone();
    set_completed(completed, &matchbuf, length);
    if matched.len() == 1 {
        return true;
    }
    for m in &matched {
        matchbuf = m.clone();
        e.msg(&format!("{:>16}\n", matchbuf));
    }
    e.msg(&format!("\n^3 {} {} found.\n", matched.len(), label));
    cut_completed(completed, &matchbuf);
    true
}

// ---------------------------------------------------------------------------
// BSP header parsing (pure parts of Cmd_GetMapList / Cmd_CheckMapsList_R)
// ---------------------------------------------------------------------------

/// Parsed `dheader_t` fields needed here (dedup struct vs bspfile.h).
#[derive(Debug, Clone, PartialEq)]
pub struct BspHeaderInfo {
    pub version: i32,
    pub ent_ofs: i32,
    pub ent_len: i32,
    pub planes_ofs: i32,
    pub planes_len: i32,
}

fn rd_i32le(bytes: &[u8], ofs: usize) -> Option<i32> {
    bytes.get(ofs..ofs + 4).map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// Parse version + ENTITIES/PLANES lumps from a BSP header prefix.
pub fn parse_bsp_header(bytes: &[u8]) -> Option<BspHeaderInfo> {
    let version = rd_i32le(bytes, 0)?;
    let lump = |idx: usize| -> Option<(i32, i32)> {
        let base = 4 + idx * 8;
        Some((rd_i32le(bytes, base)?, rd_i32le(bytes, base + 4)?))
    };
    let (ent_ofs, ent_len) = lump(LUMP_ENTITIES)?;
    let (planes_ofs, planes_len) = lump(LUMP_PLANES)?;
    Some(BspHeaderInfo { version, ent_ofs, ent_len, planes_ofs, planes_len })
}

/// Lump selection shared by both map-list functions. Returns
/// `(ofs, len, gearbox)`. The `ent_len % sizeof(dplane_t) == 0` condition
/// exists only in `Cmd_GetMapList` (`check_plane_multiple = true`); the
/// `Cmd_CheckMapsList_R` variant omits it. Unknown versions yield zeros.
pub fn bsp_lump_select(
    version: i32,
    ent_ofs: i32,
    ent_len: i32,
    planes_ofs: i32,
    planes_len: i32,
    check_plane_multiple: bool,
) -> (i32, i32, bool) {
    match version {
        Q1BSP_VERSION | HLBSP_VERSION | XTBSP_VERSION => {
            let gearbox = ent_ofs <= 1024
                && (!check_plane_multiple || ent_len % SIZEOF_DPLANE as i32 == 0);
            if gearbox {
                (planes_ofs, planes_len, true)
            } else {
                (ent_ofs, ent_len, false)
            }
        }
        _ => (0, 0, false),
    }
}

/// Paranoia extra-header check: `dextrahdr_t` sits right after
/// `dheader31_t` for XT maps, after `dheader_t` otherwise.
pub fn extra_is_paranoia(bytes: &[u8], version: i32) -> bool {
    let base = if version == XTBSP_VERSION { SIZEOF_DHEADER31 } else { SIZEOF_DHEADER };
    match (rd_i32le(bytes, base), rd_i32le(bytes, base + 4)) {
        (Some(id), Some(ver)) => id == IDEXTRAHEADER && ver == EXTRA_VERSION,
        _ => false,
    }
}

/// Engine label for a BSP version (`Cmd_GetMapList` switch).
pub fn map_title(version: i32, mapver: i32, gearbox: bool, paranoia: bool) -> &'static str {
    match version {
        Q1BSP_VERSION => {
            if mapver == 220 {
                "Half-Life Alpha"
            } else {
                "Quake"
            }
        }
        HLBSP_VERSION => {
            if gearbox {
                "Blue-Shift"
            } else if paranoia {
                "Paranoia 2"
            } else {
                "Half-Life"
            }
        }
        XTBSP_VERSION => {
            if paranoia {
                "Paranoia 2"
            } else {
                "Xash3D"
            }
        }
        _ => "??",
    }
}

// ---------------------------------------------------------------------------
// Entity-text parsing (pure; COM_ParseFile tokenization simplified)
// ---------------------------------------------------------------------------

/// Minimal `COM_ParseFile` tokenizer: whitespace-separated tokens, `"quoted"`
/// strings lose their quotes, `//` line comments skipped. Enough for the
/// `{ ... }` entity blocks parsed here.
pub fn parse_tokens(text: &str) -> Vec<String> {
    let bytes: Vec<char> = text.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c == '/' && i + 1 < bytes.len() && bytes[i + 1] == '/' {
            while i < bytes.len() && bytes[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c == '"' {
            i += 1;
            let mut tok = String::new();
            while i < bytes.len() && bytes[i] != '"' {
                tok.push(bytes[i]);
                i += 1;
            }
            i += 1; // closing quote (or EOF)
            tokens.push(tok);
            continue;
        }
        let mut tok = String::new();
        while i < bytes.len() && !bytes[i].is_whitespace() {
            tok.push(bytes[i]);
            i += 1;
        }
        tokens.push(tok);
    }
    tokens
}

/// `Q_atoi` approximation: leading signed decimal, 0 when none.
pub fn q_atoi(s: &str) -> i32 {
    let t = s.trim_start();
    let mut chars = t.chars().peekable();
    let mut sign = 1i64;
    if matches!(chars.peek(), Some('-')) {
        sign = -1;
        chars.next();
    } else if matches!(chars.peek(), Some('+')) {
        chars.next();
    }
    let mut val: i64 = 0;
    let mut any = false;
    for c in chars {
        match c.to_digit(10) {
            Some(d) => {
                val = val * 10 + d as i64;
                any = true;
            }
            None => break,
        }
    }
    if any {
        (sign * val) as i32
    } else {
        0
    }
}

/// Result of the `Cmd_GetMapList` entity scan.
#[derive(Debug, Clone, PartialEq)]
pub struct EntMapInfo {
    pub message: String,
    pub mapver: i32,
}

/// `Cmd_GetMapList` scan: `message` and `mapversion` keys of the first
/// entity block; stops at the first `}`. `message` starts empty (caller
/// passes the `^1error^7` default only when no entities were loaded).
pub fn parse_ent_for_map_list(text: &str) -> EntMapInfo {
    let tokens = parse_tokens(text);
    let mut info = EntMapInfo { message: String::new(), mapver: -1 };
    let mut it = tokens.iter().peekable();
    while let Some(tok) = it.next() {
        match tok.as_str() {
            "{" => continue,
            "}" => break,
            "message" => {
                if let Some(v) = it.next() {
                    info.message = v.clone();
                }
            }
            "mapversion" => {
                if let Some(v) = it.next() {
                    info.mapver = q_atoi(v);
                }
            }
            _ => {}
        }
    }
    info
}

/// Result of the `Cmd_CheckMapsList_R` entity scan.
#[derive(Debug, Clone, PartialEq)]
pub struct EntCheckInfo {
    pub message: String,
    pub num_spawnpoints: i32,
}

/// `Cmd_CheckMapsList_R` scan: in the worldspawn block take `message`
/// (default `"No Title"`); count entities whose `classname` equals
/// `mp_entity`; stop as soon as a spawnpoint was found.
pub fn parse_ent_for_maps_list(text: &str, mp_entity: &str) -> EntCheckInfo {
    let tokens = parse_tokens(text);
    let mut info = EntCheckInfo { message: "No Title".to_string(), num_spawnpoints: 0 };
    let mut worldspawn = true;
    let mut it = tokens.iter().peekable();
    while let Some(tok) = it.next() {
        if tok.starts_with('}') && worldspawn {
            worldspawn = false;
        } else if tok == "message" && worldspawn {
            if let Some(v) = it.next() {
                info.message = v.clone();
            }
        } else if tok == "classname" {
            if let Some(v) = it.next() {
                if v == mp_entity {
                    info.num_spawnpoints += 1;
                }
            }
        }
        if info.num_spawnpoints != 0 {
            break;
        }
    }
    info
}

// ---------------------------------------------------------------------------
// Cmd_Get*List family
// ---------------------------------------------------------------------------

/// Resolve entity text for a map: sibling `.ent` file first, else the
/// selected lump bytes (only when `lumplen >= 10`), lossy UTF-8.
fn load_ent_text(e: &impl ConEngine, bsp_bytes: &[u8], filename: &str, lump_ofs: i32, lump_len: i32) -> Option<String> {
    let mut entfilename = filename.chars().take(CS_SIZE - 1).collect::<String>();
    strip_extension(&mut entfilename);
    default_extension(&mut entfilename, ".ent");
    if let Some(b) = e.fs_load_bytes(&entfilename, true) {
        return Some(String::from_utf8_lossy(&b).into_owned());
    }
    if lump_len >= 10 && lump_ofs >= 0 {
        let ofs = lump_ofs as usize;
        let len = lump_len as usize;
        if let Some(slice) = bsp_bytes.get(ofs..ofs + len) {
            return Some(String::from_utf8_lossy(slice).into_owned());
        }
    }
    None
}

/// `Cmd_GetMapList`: complete/print map filenames with BSP-derived titles.
pub fn cmd_get_map_list(e: &mut impl ConEngine, s: &str, completed: &mut String, length: usize) -> bool {
    let gamedir_only = e.gamemaps_integer() != 0;
    let pattern = format!("maps/{}*.bsp", s);
    let files = match e.fs_search(&pattern, false, gamedir_only) {
        Some(f) if !f.is_empty() => f,
        _ => return false,
    };

    let mut matchbuf = map_file_base(&files[0]);
    set_completed(completed, &matchbuf, length);
    if files.len() == 1 {
        return true;
    }

    let mut nummaps = 0usize;
    for name in &files {
        if !eq_ci(&file_extension(name), "bsp") {
            continue;
        }
        let mut ver = -1i32;
        let mut mapver = -1i32;
        let mut gearbox = false;
        let mut paranoia = false;
        let mut message = "^1error^7".to_string();

        if let Some(bytes) = e.fs_load_bytes(name, gamedir_only) {
            let (lump_ofs, lump_len) = match parse_bsp_header(&bytes) {
                Some(h) => {
                    ver = h.version;
                    paranoia = extra_is_paranoia(&bytes, ver);
                    let (o, l, g) = bsp_lump_select(h.version, h.ent_ofs, h.ent_len, h.planes_ofs, h.planes_len, true);
                    gearbox = g;
                    (o, l)
                }
                None => (0, 0),
            };
            if let Some(ents) = load_ent_text(e, &bytes, name, lump_ofs, lump_len) {
                let info = parse_ent_for_map_list(&ents);
                message = info.message;
                mapver = info.mapver;
            }
        }

        matchbuf = map_file_base(name);
        let title = map_title(ver, mapver, gearbox, paranoia);
        e.msg(&format!("{:>16} ({}) ^3{}^7\n", matchbuf, title, message));
        nummaps += 1;
    }

    e.msg(&format!("\n^3 {} maps found.\n", nummaps));
    cut_completed(completed, &matchbuf);
    true
}

/// `Cmd_GetDemoList`.
pub fn cmd_get_demo_list(e: &mut impl ConEngine, s: &str, completed: &mut String, length: usize) -> bool {
    complete_search_list(
        e,
        &format!("demos/{}*.dem", s),
        true,
        true,
        &|ext| eq_ci(ext, "dem"),
        &|f| file_base(f),
        false,
        "demos",
        completed,
        length,
        false,
    )
}

/// `Cmd_GetMovieList`.
pub fn cmd_get_movie_list(e: &mut impl ConEngine, s: &str, completed: &mut String, length: usize) -> bool {
    complete_search_list(
        e,
        &format!("media/{}*.avi", s),
        true,
        false,
        &|ext| eq_ci(ext, "avi"),
        &|f| file_base(f),
        false,
        "movies",
        completed,
        length,
        false,
    )
}

/// `Cmd_GetMusicList`. NOTE: the C filter
/// `if( Q_stricmp(ext,"wav") || Q_stricmp(ext,"mp3")) continue;` is always
/// true, so no track is ever counted or printed. Ported faithfully.
pub fn cmd_get_music_list(e: &mut impl ConEngine, s: &str, completed: &mut String, length: usize) -> bool {
    complete_search_list(
        e,
        &format!("media/{}*.*", s),
        true,
        false,
        // C skip condition `!wav || !mp3` is always true -> keep = false.
        &|ext| !(!eq_ci(ext, "wav") || !eq_ci(ext, "mp3")),
        &|f| file_base(f),
        false,
        "soundtracks",
        completed,
        length,
        false,
    )
}

/// `Cmd_GetSavesList`.
pub fn cmd_get_saves_list(e: &mut impl ConEngine, s: &str, completed: &mut String, length: usize) -> bool {
    complete_search_list(
        e,
        &format!("save/{}*.sav", s),
        true,
        true,
        &|ext| eq_ci(ext, "sav"),
        &|f| file_base(f),
        false,
        "saves",
        completed,
        length,
        false,
    )
}

/// `Cmd_GetConfigList`: display is the full filename (256-char copy in C).
pub fn cmd_get_config_list(e: &mut impl ConEngine, s: &str, completed: &mut String, length: usize) -> bool {
    complete_search_list(
        e,
        &format!("{}*.cfg", s),
        true,
        false,
        &|ext| eq_ci(ext, "cfg"),
        &|f| f.chars().take(256).collect(),
        false,
        "configs",
        completed,
        length,
        false,
    )
}

/// `Cmd_GetSoundList`: display strips the `sound/` prefix and extension.
pub fn cmd_get_sound_list(e: &mut impl ConEngine, s: &str, completed: &mut String, length: usize) -> bool {
    const SNDDIR: &str = "sound/";
    complete_search_list(
        e,
        &format!("{}{}*.*", SNDDIR, s),
        true,
        false,
        &|ext| eq_ci(ext, "wav") || eq_ci(ext, "mp3"),
        &|f| {
            let stripped = f.strip_prefix(SNDDIR).unwrap_or(f);
            let mut out = stripped.to_string();
            strip_extension(&mut out);
            out
        },
        false,
        "sounds",
        completed,
        length,
        false,
    )
}

/// `Cmd_GetFilesList`: completion strips one leading `/`, printing uses the
/// raw filename, and the cut loop has its own slash-skipping semantics.
pub fn cmd_get_files_list(e: &mut impl ConEngine, s: &str, completed: &mut String, length: usize) -> bool {
    complete_search_list(
        e,
        &format!("{}*", s),
        true,
        false,
        &|_| true,
        &|f| f.strip_prefix('/').unwrap_or(f).to_string(),
        true,
        "files",
        completed,
        length,
        true,
    )
}

/// `Cmd_GetItemsList` (non-dedicated): empty `itemspath` means the client
/// game is not loaded (or a dedicated build) -> `false`, as in C.
pub fn cmd_get_items_list(e: &mut impl ConEngine, s: &str, completed: &mut String, length: usize) -> bool {
    let path = e.items_path();
    if path.is_empty() {
        return false;
    }
    complete_search_list(
        e,
        &format!("{}/{}*.txt", path, s),
        true,
        false,
        &|ext| eq_ci(ext, "txt"),
        &|f| file_base(f),
        false,
        "items",
        completed,
        length,
        false,
    )
}

/// `Cmd_GetCustomList` (`.hpk` files; footer word is "items" in C).
pub fn cmd_get_custom_list(e: &mut impl ConEngine, s: &str, completed: &mut String, length: usize) -> bool {
    complete_search_list(
        e,
        &format!("{}*.hpk", s),
        true,
        false,
        &|ext| eq_ci(ext, "hpk"),
        &|f| file_base(f),
        false,
        "items",
        completed,
        length,
        false,
    )
}

/// `GL_TEXTURE_MODES` from `Cmd_GetTextureModes`.
pub const GL_TEXTURE_MODES: [&str; 6] = [
    "GL_LINEAR",
    "GL_LINEAR_MIPMAP_LINEAR",
    "GL_LINEAR_MIPMAP_NEAREST",
    "GL_NEAREST",
    "GL_NEAREST_MIPMAP_LINEAR",
    "GL_NEAREST_MIPMAP_NEAREST",
];

/// `Cmd_GetTextureModes`.
pub fn cmd_get_texture_modes(e: &mut impl ConEngine, s: &str, completed: &mut String, length: usize) -> bool {
    complete_from_candidates(e, &GL_TEXTURE_MODES, s, completed, length, "filters")
}

/// `Cmd_GetGamesList`: no `game` command (stand-alone) -> `false`.
pub fn cmd_get_games_list(e: &mut impl ConEngine, s: &str, completed: &mut String, length: usize) -> bool {
    if !e.cmd_exists("game") {
        return false;
    }
    let folders = e.game_folders();
    complete_from_candidates(e, &folders, s, completed, length, "games")
}

/// `CD_COMMANDS` from `Cmd_GetCdCommands`.
pub const CD_COMMANDS: [&str; 8] = ["info", "loop", "off", "on", "pause", "play", "resume", "stop"];

/// `Cmd_GetCdCommands`.
pub fn cmd_get_cd_commands(e: &mut impl ConEngine, s: &str, completed: &mut String, length: usize) -> bool {
    complete_from_candidates(e, &CD_COMMANDS, s, completed, length, "commands")
}

// ---------------------------------------------------------------------------
// Completion dispatch table (`cmd_list[]` / `autocomplete_list_t`)
// ---------------------------------------------------------------------------

/// Which `Cmd_Get*List` a command completes with (`autocomplete_list_t.func`
/// in C; function pointers to engine-generic fns become this enum, dedup).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompletionKind {
    TextureModes,
    MapList,
    DemoList,
    SoundList,
    CustomList,
    MusicList,
    MovieList,
    ConfigList,
    ItemsList,
    GamesList,
    SavesList,
    CdCommands,
    FilesList,
}

/// One `autocomplete_list_t` row.
#[derive(Debug, Clone, Copy)]
pub struct AutocompleteEntry {
    pub name: &'static str,
    pub kind: CompletionKind,
}

/// `cmd_list[]` verbatim (terminating NULL row omitted).
pub const CMD_LIST: &[AutocompleteEntry] = &[
    AutocompleteEntry { name: "gl_texturemode", kind: CompletionKind::TextureModes },
    AutocompleteEntry { name: "map_background", kind: CompletionKind::MapList },
    AutocompleteEntry { name: "changelevel2", kind: CompletionKind::MapList },
    AutocompleteEntry { name: "changelevel", kind: CompletionKind::MapList },
    AutocompleteEntry { name: "playdemo", kind: CompletionKind::DemoList },
    AutocompleteEntry { name: "playvol", kind: CompletionKind::SoundList },
    AutocompleteEntry { name: "hpkval", kind: CompletionKind::CustomList },
    AutocompleteEntry { name: "entpatch", kind: CompletionKind::MapList },
    AutocompleteEntry { name: "music", kind: CompletionKind::MusicList },
    AutocompleteEntry { name: "movie", kind: CompletionKind::MovieList },
    AutocompleteEntry { name: "exec", kind: CompletionKind::ConfigList },
    AutocompleteEntry { name: "give", kind: CompletionKind::ItemsList },
    AutocompleteEntry { name: "drop", kind: CompletionKind::ItemsList },
    AutocompleteEntry { name: "game", kind: CompletionKind::GamesList },
    AutocompleteEntry { name: "save", kind: CompletionKind::SavesList },
    AutocompleteEntry { name: "load", kind: CompletionKind::SavesList },
    AutocompleteEntry { name: "play", kind: CompletionKind::SoundList },
    AutocompleteEntry { name: "map", kind: CompletionKind::MapList },
    AutocompleteEntry { name: "cd", kind: CompletionKind::CdCommands },
    AutocompleteEntry { name: "md5", kind: CompletionKind::FilesList },
    AutocompleteEntry { name: "crc32", kind: CompletionKind::FilesList },
];

/// Dispatch one completion kind; returns `(result, completedname)`.
pub fn dispatch_completion(e: &mut impl ConEngine, kind: CompletionKind, s: &str) -> (bool, String) {
    let mut completed = String::new();
    let ok = match kind {
        CompletionKind::TextureModes => cmd_get_texture_modes(e, s, &mut completed, MAX_STRING),
        CompletionKind::MapList => cmd_get_map_list(e, s, &mut completed, MAX_STRING),
        CompletionKind::DemoList => cmd_get_demo_list(e, s, &mut completed, MAX_STRING),
        CompletionKind::SoundList => cmd_get_sound_list(e, s, &mut completed, MAX_STRING),
        CompletionKind::CustomList => cmd_get_custom_list(e, s, &mut completed, MAX_STRING),
        CompletionKind::MusicList => cmd_get_music_list(e, s, &mut completed, MAX_STRING),
        CompletionKind::MovieList => cmd_get_movie_list(e, s, &mut completed, MAX_STRING),
        CompletionKind::ConfigList => cmd_get_config_list(e, s, &mut completed, MAX_STRING),
        CompletionKind::ItemsList => cmd_get_items_list(e, s, &mut completed, MAX_STRING),
        CompletionKind::GamesList => cmd_get_games_list(e, s, &mut completed, MAX_STRING),
        CompletionKind::SavesList => cmd_get_saves_list(e, s, &mut completed, MAX_STRING),
        CompletionKind::CdCommands => cmd_get_cd_commands(e, s, &mut completed, MAX_STRING),
        CompletionKind::FilesList => cmd_get_files_list(e, s, &mut completed, MAX_STRING),
    };
    (ok, completed)
}

// ---------------------------------------------------------------------------
// maps.lst generation (`Cmd_CheckMapsList_R` / `Cmd_CheckMapsList`)
// ---------------------------------------------------------------------------

/// `Cmd_CheckMapsList_R(fRefresh, onlyingamedir)`: reuse an existing
/// `maps.lst`, else generate it from all `maps/*.bsp` that contain a
/// player-spawn entity; falls back from gamedir to basedir when the mod
/// has no maps (recursion in C).
pub fn cmd_check_maps_list_r(e: &mut impl ConEngine, refresh: bool, only_in_gamedir: bool) -> bool {
    if e.fs_file_size("maps.lst", only_in_gamedir) > 0 && !refresh {
        e.msg_dev(
            D_NOTE,
            &format!("maps.lst found: {}\n", if only_in_gamedir { "basedir" } else { "gamedir" }),
        );
        return true;
    }

    let files = match e.fs_search("maps/*.bsp", false, only_in_gamedir) {
        Some(f) => f,
        None => {
            if only_in_gamedir {
                return cmd_check_maps_list_r(e, refresh, false);
            }
            return false;
        }
    };

    let mp_entity = e.mp_entity();
    let mut buffer = String::new();
    for name in &files {
        if !eq_ci(&file_extension(name), "bsp") {
            continue;
        }
        let mapname = file_base(name);
        if let Some(bytes) = e.fs_load_bytes(name, only_in_gamedir) {
            let (lump_ofs, lump_len) = match parse_bsp_header(&bytes) {
                Some(h) => {
                    let (o, l, _) = bsp_lump_select(h.version, h.ent_ofs, h.ent_len, h.planes_ofs, h.planes_len, false);
                    (o, l)
                }
                None => (0, 0),
            };
            let mut message = "No Title".to_string();
            let mut spawnpoints = 0;
            if let Some(ents) = load_ent_text(e, &bytes, name, lump_ofs, lump_len) {
                let info = parse_ent_for_maps_list(&ents, &mp_entity);
                message = info.message;
                spawnpoints = info.num_spawnpoints;
            }
            if spawnpoints != 0 {
                buffer.push_str(&format!("{} \"{}\"\n", mapname, message));
            }
        }
    }

    if buffer.is_empty() {
        if only_in_gamedir {
            return cmd_check_maps_list_r(e, refresh, false);
        }
        return false;
    }

    e.fs_write_file("maps.lst", buffer.as_bytes())
}

/// `Cmd_CheckMapsList(fRefresh)`.
pub fn cmd_check_maps_list(e: &mut impl ConEngine, refresh: bool) -> bool {
    cmd_check_maps_list_r(e, refresh, true)
}

// ---------------------------------------------------------------------------
// Config-writing line formats (`Cmd_Write*` callbacks) and writers
// ---------------------------------------------------------------------------

fn write_cvar_line(prefix: &str, name: &str, string: &str, desc: Option<&str>) -> Option<String> {
    match desc {
        None => None,
        Some(d) if d.is_empty() => None,
        _ => Some(format!("{}{} \"{}\"\n", prefix, name, string)),
    }
}

/// `Cmd_WriteCvar`: `name "string"`, skipping phantom (no-desc) cvars.
pub fn cmd_write_cvar(name: &str, string: &str, desc: Option<&str>) -> Option<String> {
    write_cvar_line("", name, string, desc)
}

/// `Cmd_WriteServerCvar`: `set name "string"`.
pub fn cmd_write_server_cvar(name: &str, string: &str, desc: Option<&str>) -> Option<String> {
    write_cvar_line("set ", name, string, desc)
}

/// `Cmd_WriteOpenGLCvar`: `setgl name "string"`.
pub fn cmd_write_opengl_cvar(name: &str, string: &str, desc: Option<&str>) -> Option<String> {
    write_cvar_line("setgl ", name, string, desc)
}

/// `Cmd_WriteRenderCvar`: `setr name "string"`.
pub fn cmd_write_render_cvar(name: &str, string: &str, desc: Option<&str>) -> Option<String> {
    write_cvar_line("setr ", name, string, desc)
}

/// `Cmd_WriteHelp`: `name\t\t\t"desc"`; skips phantom cmds (no desc),
/// blank descriptions and key bindings (`+`/`-` prefix).
pub fn cmd_write_help(name: &str, desc: Option<&str>) -> Option<String> {
    let desc = desc?;
    if desc.is_empty() {
        return None;
    }
    if name.starts_with('+') || name.starts_with('-') {
        return None;
    }
    Some(format!("{}\t\t\t\"{}\"\n", name, desc))
}

fn cvar_lines<F: Fn(&str, &str, Option<&str>) -> Option<String>>(
    e: &impl ConEngine,
    flags: u32,
    f: F,
) -> Vec<String> {
    e.cvar_entries(flags)
        .iter()
        .filter_map(|(n, s, d)| f(n, s, Some(d.as_str())))
        .collect()
}

/// `Cmd_WriteVariables` lines (CVAR_ARCHIVE).
pub fn cmd_write_variables_lines(e: &impl ConEngine) -> Vec<String> {
    cvar_lines(e, CVAR_ARCHIVE, cmd_write_cvar)
}

/// `Cmd_WriteServerVariables` lines (CVAR_SERVERNOTIFY, with header).
pub fn cmd_write_server_variables_lines(e: &impl ConEngine) -> Vec<String> {
    let mut lines = vec!["// servernotify cvars\n".to_string()];
    lines.extend(cvar_lines(e, CVAR_SERVERNOTIFY, cmd_write_server_cvar));
    lines
}

/// `Cmd_WriteOpenGLVariables` lines (CVAR_GLCONFIG).
pub fn cmd_write_opengl_variables_lines(e: &impl ConEngine) -> Vec<String> {
    cvar_lines(e, CVAR_GLCONFIG, cmd_write_opengl_cvar)
}

/// `Cmd_WriteRenderVariables` lines (CVAR_RENDERINFO).
pub fn cmd_write_render_variables_lines(e: &impl ConEngine) -> Vec<String> {
    cvar_lines(e, CVAR_RENDERINFO, cmd_write_render_cvar)
}

/// Callback-style `Cmd_WriteVariables` over a sink (chars written sum).
pub fn cmd_write_variables(e: &impl ConEngine, out: &mut dyn FnMut(&str) -> usize) {
    for line in cmd_write_variables_lines(e) {
        out(&line);
    }
}

/// Callback-style `Cmd_WriteServerVariables`.
pub fn cmd_write_server_variables(e: &impl ConEngine, out: &mut dyn FnMut(&str) -> usize) {
    for line in cmd_write_server_variables_lines(e) {
        out(&line);
    }
}

/// Callback-style `Cmd_WriteOpenGLVariables`.
pub fn cmd_write_opengl_variables(e: &impl ConEngine, out: &mut dyn FnMut(&str) -> usize) {
    for line in cmd_write_opengl_variables_lines(e) {
        out(&line);
    }
}

/// Callback-style `Cmd_WriteRenderVariables`.
pub fn cmd_write_render_variables(e: &impl ConEngine, out: &mut dyn FnMut(&str) -> usize) {
    for line in cmd_write_render_variables_lines(e) {
        out(&line);
    }
}

fn cfg_header(e: &mut impl ConEngine, f: &FileHandle, subtitle: &str) {
    e.fs_printf(f, "//=======================================================================\n");
    e.fs_printf(
        f,
        &format!("//\t\t\tCopyright Flying With Gauss Team {} ©\n", e.timestamp(TIME_YEAR_ONLY)),
    );
    e.fs_printf(f, &format!("//\t\t\t{}\n", subtitle));
    e.fs_printf(f, "//=======================================================================\n");
}

/// `CFG_END(f, x)` macro: print the end marker; on success rotate
/// `x.new -> x`, `x -> x.bak`; otherwise close and report the error.
pub fn cfg_end(e: &mut impl ConEngine, f: &FileHandle, name: &str) -> bool {
    let line = format!("// end of {}\n", name);
    let written = e.fs_printf(f, &line);
    // C: FS_Printf(...) >= (int)sizeof("// end of " x "\n") - 2  (sizeof includes NUL)
    if written >= line.len() + 1 - 2 {
        e.fs_close(*f);
        e.fs_delete(&format!("{}.bak", name));
        e.fs_rename(name, &format!("{}.bak", name));
        e.fs_delete(name);
        e.fs_rename(&format!("{}.new", name), name);
        true
    } else {
        e.fs_close(*f);
        e.msg_dev(D_ERROR, &format!("could not update {}\n", name));
        false
    }
}

// ---------------------------------------------------------------------------
// Host_Write* config writers + Key_EnumCmds_f
// ---------------------------------------------------------------------------

/// Dedicated-build body of `Host_WriteConfig` (`#ifdef XASH_DEDICATED`):
/// only `NET_SaveMasters()` runs.
pub fn host_write_config_dedicated(e: &mut impl ConEngine) {
    e.net_save_masters();
}

/// `Host_WriteConfig()`: writes `config.cfg` (archived cvars) and, when the
/// keyboard config changed, `keyboard.cfg`. `dedicated` mirrors the C
/// `#ifdef XASH_DEDICATED` compile-time switch.
pub fn host_write_config(e: &mut impl ConEngine, dedicated: bool) {
    if dedicated {
        host_write_config_dedicated(e);
        return;
    }

    if !e.client_loaded() || e.sys_check_parm("-nowriteconfig") {
        e.msg_dev(D_NOTE, "Client not loaded, skipping config save!\n");
        return; // C `return` here also skips NET_SaveMasters (kept faithful)
    }

    e.msg_dev(D_NOTE, "Host_WriteConfig()\n");

    match e.fs_open_write("config.cfg.new", true) {
        Some(f) => {
            cfg_header(e, &f, "config.cfg - archive of cvars");
            for line in cmd_write_variables_lines(e) {
                e.fs_printf(&f, &line);
            }
            e.fs_printf(&f, "exec keyboard.cfg\n");
            e.fs_printf(&f, "exec userconfig.cfg\n");
            cfg_end(e, &f, "config.cfg");
        }
        None => e.msg_dev(D_ERROR, "Couldn't write config.cfg.\n"),
    }

    if e.cls_initialized() && (e.keybind_changed() || !e.fs_file_exists("keyboard.cfg", true)) {
        match e.fs_open_write("keyboard.cfg.new", true) {
            Some(f) => {
                cfg_header(e, &f, "keyboard.cfg - archive of keybindings");
                e.key_write_bindings(&f);
                if e.kb_button_down("in_mlook") == Some(true) {
                    e.fs_printf(&f, "+mlook\n");
                }
                if e.kb_button_down("in_jlook") == Some(true) {
                    e.fs_printf(&f, "+jlook\n");
                }
                cfg_end(e, &f, "keyboard.cfg");
            }
            None => e.msg_dev(D_ERROR, "Couldn't write keyboard.cfg.\n"),
        }
    } else {
        e.msg_dev(D_NOTE, "Keyboard configuration not changed\n");
    }

    e.net_save_masters();
}

/// `Host_WriteGameConfig(name)`: serverinfo cvars into `server.cfg`-style
/// file via `.new` rotation.
pub fn host_write_game_config(e: &mut impl ConEngine, name: &str) {
    let oldconfigfile = format!("{}.bak", name);
    let newconfigfile = format!("{}.new", name);

    e.sv_init_game_progs();

    match e.fs_open_write(&newconfigfile, false) {
        Some(f) => {
            cfg_header(e, &f, &format!("{} - multiplayer config", name));
            for line in cmd_write_server_variables_lines(e) {
                e.fs_printf(&f, &line);
            }
            e.cscr_write_game_cvars(&f, "user.scr");
            e.cscr_write_game_cvars(&f, "settings.scr");
            e.fs_close(f);
            e.fs_rename(name, &oldconfigfile);
            e.fs_delete(name);
            e.fs_rename(&newconfigfile, name);
            e.fs_delete(&oldconfigfile);
        }
        None => e.msg_dev(D_ERROR, &format!("Couldn't write game settings file {}.\n", name)),
    }
}

/// `Host_WriteOpenGLConfig()`.
pub fn host_write_opengl_config(e: &mut impl ConEngine) {
    e.msg_dev(D_NOTE, "Host_WriteGLConfig()\n");
    if e.sys_check_parm("-nowriteconfig") {
        return;
    }
    match e.fs_open_write("opengl.cfg.new", false) {
        Some(f) => {
            cfg_header(e, &f, "opengl.cfg - archive of opengl extension cvars");
            for line in cmd_write_opengl_variables_lines(e) {
                e.fs_printf(&f, &line);
            }
            cfg_end(e, &f, "opengl.cfg");
        }
        None => e.msg_dev(D_ERROR, "Can't update opengl.cfg.\n"),
    }
}

/// `Host_WriteVideoConfig()`.
pub fn host_write_video_config(e: &mut impl ConEngine) {
    if e.host_is_dedicated() {
        return;
    }
    e.msg_dev(D_NOTE, "Host_WriteVideoConfig()\n");
    if e.sys_check_parm("-nowriteconfig") {
        return;
    }
    match e.fs_open_write("video.cfg.new", false) {
        Some(f) => {
            cfg_header(e, &f, "video.cfg - archive of renderer variables");
            for line in cmd_write_render_variables_lines(e) {
                e.fs_printf(&f, &line);
            }
            cfg_end(e, &f, "video.cfg");
        }
        None => e.msg_dev(D_ERROR, "Can't update video.cfg.\n"),
    }
}

/// `Key_EnumCmds_f()`: dump all cvars+cmds with descriptions to
/// `../help.txt` (refuses to overwrite an existing one).
pub fn key_enum_cmds_f(e: &mut impl ConEngine) {
    e.fs_allow_direct_paths(true);
    if e.fs_file_exists("../help.txt", false) {
        e.msg("help.txt already exist\n");
        e.fs_allow_direct_paths(false);
        return;
    }

    match e.fs_open_write("../help.txt", false) {
        Some(f) => {
            cfg_header(e, &f, "help.txt - xash commands and console variables");
            e.fs_printf(&f, "\n\n\t\t\tconsole variables\n\n");
            for (n, _, d) in e.cvar_entries(0) {
                if let Some(line) = cmd_write_help(&n, Some(&d)) {
                    e.fs_printf(&f, &line);
                }
            }
            e.fs_printf(&f, "\n\n\t\t\tconsole commands\n\n");
            for (n, d) in e.cmd_entries() {
                if let Some(line) = cmd_write_help(&n, Some(&d)) {
                    e.fs_printf(&f, &line);
                }
            }
            e.fs_printf(&f, "\n\n");
            e.fs_close(f);
            e.msg("help.txt created\n");
        }
        None => e.msg_dev(D_ERROR, "Couldn't write help.txt.\n"),
    }
    e.fs_allow_direct_paths(false);
}

// ---------------------------------------------------------------------------
// Com_EscapeCommand + DBG_AssertFunction
// ---------------------------------------------------------------------------

/// `Com_EscapeCommand(new, old, len, scripting)`: escape `"` as `\"`, and
/// `$` as `$$` when scripting is enabled; stops when the output budget of
/// `len` (including the C NUL terminator) is exhausted (`len > 1` loop).
pub fn com_escape_command(old: &str, len: usize, scripting: bool) -> String {
    let mut remaining = len as i64;
    let mut out = String::new();
    for c in old.chars() {
        if remaining <= 1 {
            break;
        }
        if c == '"' {
            out.push('\\');
            remaining -= 1;
        }
        if scripting && c == '$' {
            out.push('$');
            remaining -= 1;
        }
        out.push(c);
        remaining -= 1;
    }
    out
}

/// `Com_EscapeCommand` reading `cmd_scripting` from the engine.
pub fn com_escape_command_with(e: &impl ConEngine, old: &str, len: usize) -> String {
    com_escape_command(old, len, e.cvar_integer("cmd_scripting") != 0)
}

/// `DBG_AssertFunction` (`#ifdef _DEBUG` in C): report a failed assert.
pub fn dbg_assert_function(
    e: &mut impl ConEngine,
    expr_ok: bool,
    expr: &str,
    file: &str,
    line: i32,
    message: Option<&str>,
) {
    if expr_ok {
        return;
    }
    match message {
        Some(m) => e.msg_dev(AT_ERROR, &format!("ASSERT FAILED:\n {} \n({}@{})\n{}\n", expr, file, line, m)),
        None => e.msg_dev(AT_ERROR, &format!("ASSERT FAILED:\n {} \n({}@{})\n", expr, file, line)),
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[derive(Default)]
    struct Mock {
        msgs: Vec<String>,
        dev_msgs: Vec<(String, String)>,
        search: Option<Vec<String>>,
        args: Vec<String>,
        cmds: Vec<(String, String)>,
        cvars: Vec<(String, String, String)>,
        games: Vec<String>,
        items: String,
        bytes: Vec<u8>,
        written_files: RefCell<Vec<(String, Vec<u8>)>>,
        script_cvar: i32,
        open_ok: bool,
        printed: Vec<String>,
        loaded: bool,
        renames: Vec<(String, String)>,
    }

    impl Mock {
        fn new() -> Self {
            Mock { open_ok: true, loaded: true, ..Default::default() }
        }
        fn all_msgs(&self) -> String {
            self.msgs.concat()
        }
    }

    impl ConEngine for Mock {
        fn msg(&mut self, t: &str) {
            self.msgs.push(t.to_string());
        }
        fn msg_dev(&mut self, l: &str, t: &str) {
            self.dev_msgs.push((l.to_string(), t.to_string()));
        }
        fn tokenize(&mut self, s: &str) {
            self.args = s.split_whitespace().map(|x| x.to_string()).collect();
        }
        fn argc(&self) -> usize {
            self.args.len()
        }
        fn argv(&self, i: usize) -> String {
            self.args.get(i).cloned().unwrap_or_default()
        }
        fn cmd_entries(&self) -> Vec<(String, String)> {
            self.cmds.clone()
        }
        fn cvar_entries(&self, _f: u32) -> Vec<(String, String, String)> {
            self.cvars.clone()
        }
        fn cvar_integer(&self, name: &str) -> i32 {
            if name == "cmd_scripting" {
                self.script_cvar
            } else {
                0
            }
        }
        fn cmd_exists(&self, name: &str) -> bool {
            name == "game"
        }
        fn game_folders(&self) -> Vec<String> {
            self.games.clone()
        }
        fn items_path(&self) -> String {
            self.items.clone()
        }
        fn mp_entity(&self) -> String {
            "info_player_start".to_string()
        }
        fn fs_search(&self, _p: &str, _c: bool, _g: bool) -> Option<Vec<String>> {
            self.search.clone()
        }
        fn fs_load_bytes(&self, _p: &str, _g: bool) -> Option<Vec<u8>> {
            if self.bytes.is_empty() {
                None
            } else {
                Some(self.bytes.clone())
            }
        }
        fn fs_write_file(&self, p: &str, b: &[u8]) -> bool {
            self.written_files.borrow_mut().push((p.to_string(), b.to_vec()));
            true
        }
        fn fs_open_write(&mut self, _p: &str, _g: bool) -> Option<FileHandle> {
            if self.open_ok {
                Some(FileHandle(1))
            } else {
                None
            }
        }
        fn fs_printf(&mut self, _f: &FileHandle, t: &str) -> usize {
            self.printed.push(t.to_string());
            t.len()
        }
        fn fs_rename(&mut self, a: &str, b: &str) {
            self.renames.push((a.to_string(), b.to_string()));
        }
        fn timestamp(&self, _m: u32) -> String {
            "2026".to_string()
        }
        fn client_loaded(&self) -> bool {
            self.loaded
        }
    }

    fn bsp_bytes(version: i32, ent_ofs: usize, ent_text: &str) -> Vec<u8> {
        let mut b = vec![0u8; 4096];
        b[0..4].copy_from_slice(&version.to_le_bytes());
        // LUMP_ENTITIES at 4: ofs,len ; LUMP_PLANES at 12: ofs,len
        b[4..8].copy_from_slice(&(ent_ofs as i32).to_le_bytes());
        b[8..12].copy_from_slice(&(ent_text.len() as i32).to_le_bytes());
        b[12..16].copy_from_slice(&512i32.to_le_bytes());
        b[16..20].copy_from_slice(&10i32.to_le_bytes());
        b[ent_ofs..ent_ofs + ent_text.len()].copy_from_slice(ent_text.as_bytes());
        b
    }

    #[test]
    fn escape_command() {
        assert_eq!(com_escape_command("say \"hi\"", 64, false), "say \\\"hi\\\"");
        assert_eq!(com_escape_command("echo $x", 64, true), "echo $$x");
        assert_eq!(com_escape_command("echo $x", 64, false), "echo $x");
        assert_eq!(com_escape_command("abcdef", 3, false), "ab");
        assert_eq!(com_escape_command("", 64, true), "");
    }

    #[test]
    fn check_name_backslash() {
        assert!(cmd_check_name("map", "map"));
        assert!(cmd_check_name("\\MAP", "map"));
        assert!(!cmd_check_name("music", "map"));
    }

    #[test]
    fn texture_modes_multi_and_cut() {
        let mut e = Mock::new();
        let mut completed = String::new();
        assert!(cmd_get_texture_modes(&mut e, "GL_L", &mut completed, MAX_STRING));
        assert_eq!(completed, "GL_LINEAR");
        assert!(e.all_msgs().contains("3 filters found."));

        let mut e2 = Mock::new();
        let mut c2 = String::new();
        assert!(cmd_get_texture_modes(&mut e2, "GL_NEAREST_MIPMAP_NEAREST", &mut c2, MAX_STRING));
        assert_eq!(c2, "GL_NEAREST_MIPMAP_NEAREST");

        let mut e3 = Mock::new();
        let mut c3 = String::new();
        assert!(!cmd_get_texture_modes(&mut e3, "ZZZ", &mut c3, MAX_STRING));
    }

    #[test]
    fn cd_commands() {
        let mut e = Mock::new();
        let mut completed = String::new();
        assert!(cmd_get_cd_commands(&mut e, "p", &mut completed, MAX_STRING));
        assert_eq!(completed, "p");
        assert!(e.all_msgs().contains("2 commands found."));
    }

    #[test]
    fn demo_list_cut() {
        let mut e = Mock::new();
        e.search = Some(vec![
            "demos/alfa.dem".into(),
            "demos/alpine.dem".into(),
            "demos/beta.txt".into(),
        ]);
        let mut completed = String::new();
        assert!(cmd_get_demo_list(&mut e, "a", &mut completed, MAX_STRING));
        assert_eq!(completed, "al");
        assert!(e.all_msgs().contains("2 demos found."));
    }

    #[test]
    fn music_bug_preserved() {
        // C filter is always-true => nothing counted/printed, 0 found.
        let mut e = Mock::new();
        e.search = Some(vec!["media/a.wav".into(), "media/b.mp3".into()]);
        let mut completed = String::new();
        assert!(cmd_get_music_list(&mut e, "", &mut completed, MAX_STRING));
        assert!(e.all_msgs().contains("0 soundtracks found."));
    }

    #[test]
    fn games_require_game_cmd() {
        let mut e = Mock::new();
        e.games = vec!["valve".into(), "cstrike".into()];
        let mut completed = String::new();
        assert!(cmd_get_games_list(&mut e, "v", &mut completed, MAX_STRING));
        assert_eq!(completed, "valve");
    }

    #[test]
    fn bsp_helpers() {
        // gearbox: ent_ofs <= 1024 (GetMapList also requires len % 20 == 0)
        assert_eq!(bsp_lump_select(30, 100, 40, 900, 60, true), (900, 60, true));
        assert_eq!(bsp_lump_select(30, 100, 41, 900, 60, true), (100, 41, false));
        assert_eq!(bsp_lump_select(30, 100, 41, 900, 60, false), (900, 60, true));
        assert_eq!(bsp_lump_select(99, 100, 40, 900, 60, false), (0, 0, false));
        assert_eq!(map_title(29, 220, false, false), "Half-Life Alpha");
        assert_eq!(map_title(30, -1, true, false), "Blue-Shift");
        assert_eq!(map_title(31, -1, false, true), "Paranoia 2");
        assert_eq!(map_title(7, -1, false, false), "??");

        let text = "{ \"message\" \"Hello\" \"mapversion\" \"220\" }";
        let bytes = bsp_bytes(30, 200, text);
        let h = parse_bsp_header(&bytes).unwrap();
        assert_eq!(h.version, 30);
        assert_eq!(h.ent_ofs, 200);
        assert!(!extra_is_paranoia(&bytes, 30));

        let mut pb = vec![0u8; 512];
        pb[SIZEOF_DHEADER..SIZEOF_DHEADER + 4].copy_from_slice(&IDEXTRAHEADER.to_le_bytes());
        pb[SIZEOF_DHEADER + 4..SIZEOF_DHEADER + 8].copy_from_slice(&EXTRA_VERSION.to_le_bytes());
        assert!(extra_is_paranoia(&pb, 30));
    }

    #[test]
    fn ent_parsing() {
        let get = parse_ent_for_map_list("{ \"message\" \"T\" \"mapversion\" \"42\" } { \"message\" \"X\" }");
        assert_eq!(get.message, "T");
        assert_eq!(get.mapver, 42);

        let check_text = "{ \"classname\" \"worldspawn\" \"message\" \"My Map\" } \
                          { \"classname\" \"info_player_start\" }";
        let chk = parse_ent_for_maps_list(check_text, "info_player_start");
        assert_eq!(chk.message, "My Map");
        assert_eq!(chk.num_spawnpoints, 1);
    }

    #[test]
    fn map_list_single_and_multi() {
        let ent = "{ \"message\" \"T\" \"mapversion\" \"220\" }";
        let mut e = Mock::new();
        e.search = Some(vec!["maps/a.bsp".into(), "maps/ab.bsp".into()]);
        e.bytes = bsp_bytes(Q1BSP_VERSION, 200, ent);
        let mut completed = String::new();
        assert!(cmd_get_map_list(&mut e, "a", &mut completed, MAX_STRING));
        assert_eq!(completed, "a");
        assert!(e.all_msgs().contains("Half-Life Alpha"));
        assert!(e.all_msgs().contains("2 maps found."));
    }

    #[test]
    fn check_maps_list_generates() {
        let ent = "{ \"classname\" \"worldspawn\" \"message\" \"My Map\" } { \"classname\" \"info_player_start\" }";
        let mut e = Mock::new();
        e.search = Some(vec!["maps/test1.bsp".into()]);
        e.bytes = bsp_bytes(HLBSP_VERSION, 200, ent);
        assert!(cmd_check_maps_list(&mut e, true));
        let written = e.written_files.borrow();
        assert_eq!(written.len(), 1);
        assert_eq!(written[0].0, "maps.lst");
        assert_eq!(String::from_utf8_lossy(&written[0].1), "test1 \"My Map\"\n");
    }

    #[test]
    fn autocompleter_filters_and_prefix() {
        let mut st = AutoCompleter::new();
        st.completion_string = "ma".to_string();
        st.add_to_list("@secret");
        st.add_to_list("music");
        st.add_to_list("map");
        st.add_to_list("Map2");
        assert_eq!(st.match_count(), 2);
        st.sort_cmds();
        assert_eq!(st.compute_shortest_match(), "map");
    }

    #[test]
    fn complete_command_single_match() {
        let mut e = Mock::new();
        e.cmds = vec![("map".into(), String::new()), ("music".into(), String::new())];
        let mut st = AutoCompleter::new();
        let mut field = Field { buffer: "\\ma".to_string(), ..Default::default() };
        con_complete_command(&mut e, &mut st, &mut field);
        assert_eq!(field.buffer, "\\map ");
        assert_eq!(field.cursor, 5);
    }

    #[test]
    fn auto_complete_string_strips_backslash() {
        let mut e = Mock::new();
        e.cmds = vec![("god".into(), String::new())];
        let mut st = AutoCompleter::new();
        let mut s = "\\go".to_string();
        cmd_auto_complete(&mut e, &mut st, &mut s);
        assert_eq!(s, "god ");
    }

    #[test]
    fn write_cvar_lines() {
        assert_eq!(cmd_write_cvar("sv_x", "1", Some("d")).unwrap(), "sv_x \"1\"\n");
        assert_eq!(cmd_write_cvar("sv_x", "1", Some("")), None);
        assert_eq!(cmd_write_cvar("sv_x", "1", None), None);
        assert_eq!(cmd_write_server_cvar("sv_x", "1", Some("d")).unwrap(), "set sv_x \"1\"\n");
        assert_eq!(cmd_write_opengl_cvar("gl_x", "1", Some("d")).unwrap(), "setgl gl_x \"1\"\n");
        assert_eq!(cmd_write_render_cvar("r_x", "1", Some("d")).unwrap(), "setr r_x \"1\"\n");
        assert_eq!(cmd_write_help("+jump", Some("d")), None);
        assert_eq!(cmd_write_help("x", Some("")), None);
        assert_eq!(cmd_write_help("x", Some("d")).unwrap(), "x\t\t\t\"d\"\n");
    }

    #[test]
    fn concat_remaining_cases() {
        let mut buf = "\\map".to_string();
        let argv = vec!["map".to_string(), "arg with space".to_string()];
        // start found in src: append remainder after first "ma"
        concat_remaining(&mut buf, "\\map arg1 arg2", "ma", &argv);
        let _ = &buf;

        let mut buf2 = "\\god".to_string();
        concat_remaining(&mut buf2, "\\god x", "zz", &argv);
        assert_eq!(buf2, "\\god \"arg with space\"");
    }

    #[test]
    fn path_helpers() {
        assert_eq!(file_extension("maps/a.BSP"), "BSP");
        assert_eq!(file_base("maps/a.bsp"), "a");
        assert_eq!(map_file_base("maps/a.bsp"), "a");
        let mut s = "maps/a.bsp".to_string();
        strip_extension(&mut s);
        assert_eq!(s, "maps/a");
        let mut s2 = "maps/a".to_string();
        default_extension(&mut s2, ".ent");
        assert_eq!(s2, "maps/a.ent");
    }

    #[test]
    fn host_write_config_not_loaded_skips() {
        let mut e = Mock::new();
        e.loaded = false;
        host_write_config(&mut e, false);
        assert!(e.printed.is_empty());
        assert!(e.dev_msgs.iter().any(|(_, t)| t.contains("skipping config save")));
    }
}
