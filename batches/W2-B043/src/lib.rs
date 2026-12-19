//! Port of `engine/common/cvar.c` (Xash3D FWGS) — the console variable
//! system core. Types/flags mirror `convar_t`/`cvar_flags_t` from
//! `engine/common/crtlib.h` (the shared `cvar_t` layout lives in
//! `cvardef.h`, included by crtlib.h; a gamedll-owned `cvar_t` is modeled
//! here by [`Cvar`] passed to [`CvarSystem::register_variable`] — dedup
//! candidate for a future shared types crate).
//!
//! C function -> Rust mapping (snake_case):
//!   Cvar_GetList -> [`CvarSystem::order`] iteration / [`CvarSystem::names`]
//!   Cvar_GetName -> [`Cvar::name`] field
//!   Cvar_FindVar -> [`CvarSystem::find`] (case-insensitive, like Q_stricmp)
//!   Cvar_VariableValue/Integer/String -> [`CvarSystem::variable_value`] etc.
//!   Cvar_LookupVars -> [`CvarSystem::lookup_vars`] (setpair_t callback)
//!   Cvar_Get -> [`CvarSystem::get`]
//!   Cvar_RegisterVariable -> [`CvarSystem::register_variable`]
//!   Cvar_Set2/Set/SetLatched -> [`CvarSystem::set2`] / `set` / `set_latched`
//!   Cvar_FullSet -> [`CvarSystem::full_set`]
//!   Cvar_DirectSet -> [`CvarSystem::direct_set`]
//!   Cvar_SetFloat -> [`CvarSystem::set_float`]
//!   Cvar_Reset -> [`CvarSystem::reset`]
//!   Cvar_SetCheatState -> [`CvarSystem::set_cheat_state`]
//!   Cvar_Command -> [`CvarSystem::command`]
//!   Cvar_Toggle_f/Set_f/SetU_f/SetP_f/SetS_f/SetA_f/SetR_f/SetGL_f/Reset_f
//!     -> `toggle_f`, `set_f`, `setu_f`, `setp_f`, `sets_f`, `seta_f`,
//!        `setr_f`, `setgl_f`, `reset_f`
//!   Cvar_List_f -> [`CvarSystem::list_f`] (+ pure [`CvarSystem::cvar_list_string`])
//!   Cvar_Restart_f -> [`CvarSystem::restart_f`]  (console "unsetall")
//!   Cvar_Latched_f / Cvar_LatchedVideo_f -> `latched_f` / `latched_video_f`
//!   Cvar_Unlink_f / Cvar_Unlink -> `unlink_f` / `unlink`
//!   Cvar_Init -> [`CvarSystem::init`]
//!   Cvar_WriteVariables -> [`CvarSystem::write_variables`] (see SUMMARY:
//!     only a declaration exists in this snapshot; format reconstructed)
//!   Cvar_Userinfo/Serverinfo/Physicinfo (infostring.c, via LookupVars)
//!     -> [`CvarSystem::info_string`]
//!
//! Console/cmd dependencies (`Msg`/`MsgDev`, `Cmd_Exists`, `Cmd_AddCommand`)
//! go through the local [`ConsoleHost`] trait. Host state read by the C code
//! (`sv_cheats`, `host_serverstate`, `host_gameloaded`, `host_clientloaded`)
//! is read from the registry itself, exactly like the C code does.

use std::cell::RefCell;
use std::collections::HashMap;

// ---------------------------------------------------------------------------
// cvar_flags_t (crtlib.h), BIT(n) == 1 << n
// ---------------------------------------------------------------------------

pub const CVAR_ARCHIVE: i32 = 1 << 0; // set to cause it to be saved to config.cfg
pub const CVAR_USERINFO: i32 = 1 << 1; // added to userinfo when changed
pub const CVAR_SERVERNOTIFY: i32 = 1 << 2; // notifies players when changed
pub const CVAR_EXTDLL: i32 = 1 << 3; // defined by external DLL
pub const CVAR_CLIENTDLL: i32 = 1 << 4; // defined by the client dll
pub const CVAR_PROTECTED: i32 = 1 << 5; // server cvar, password etc.
pub const CVAR_SPONLY: i32 = 1 << 6; // cannot be changed by clients in multiplayer
pub const CVAR_PRINTABLEONLY: i32 = 1 << 7; // string cannot contain unprintable chars
pub const CVAR_UNLOGGED: i32 = 1 << 8; // don't log changes
pub const CVAR_NOEXTRAWHITESPACE: i32 = 1 << 9; // strip leading/trailing whitespace
pub const CVAR_SERVERINFO: i32 = 1 << 10; // added to serverinfo when changed
pub const CVAR_PHYSICINFO: i32 = 1 << 11; // added to physinfo when changed
pub const CVAR_RENDERINFO: i32 = 1 << 12; // save to opengl.cfg
pub const CVAR_CHEAT: i32 = 1 << 13; // can not be changed if cheats are disabled
pub const CVAR_INIT: i32 = 1 << 14; // don't allow change from console
pub const CVAR_LATCH: i32 = 1 << 15; // save changes until server restart
pub const CVAR_READ_ONLY: i32 = 1 << 16; // display only, cannot be set by user
pub const CVAR_LATCH_VIDEO: i32 = 1 << 17; // save changes until render restart
pub const CVAR_USER_CREATED: i32 = 1 << 18; // created by a set command
pub const CVAR_GLCONFIG: i32 = 1 << 19; // set to cause it to be saved to opengl.cfg
pub const CVAR_LOCALONLY: i32 = 1 << 20; // can be set only from local buffers

/// `MAX_CMD_TOKENS` (common.h) — misused by Cvar_Set_f as its buffer size.
const MAX_CMD_TOKENS: usize = 80;

// ---------------------------------------------------------------------------
// Q_atoi / Q_atof (crtlib.c) — faithful ports, incl. hex and 'c literals.
// ---------------------------------------------------------------------------

pub fn q_atoi(s: &str) -> i32 {
    let b = s.as_bytes();
    let mut i = 0usize;
    while i < b.len() && b[i] == b' ' {
        i += 1;
    }
    if i >= b.len() {
        return 0;
    }
    let mut sign: i32 = 1;
    if b[i] == b'-' {
        sign = -1;
        i += 1;
    }
    // hex
    if i + 1 < b.len() && b[i] == b'0' && (b[i + 1] == b'x' || b[i + 1] == b'X') {
        i += 2;
        let mut val: i32 = 0;
        loop {
            if i >= b.len() {
                return val.wrapping_mul(sign);
            }
            let c = b[i];
            i += 1;
            if c.is_ascii_digit() {
                val = (val << 4).wrapping_add((c - b'0') as i32);
            } else if (b'a'..=b'f').contains(&c) {
                val = (val << 4).wrapping_add((c - b'a') as i32 + 10);
            } else if (b'A'..=b'F').contains(&c) {
                val = (val << 4).wrapping_add((c - b'A') as i32 + 10);
            } else {
                return val.wrapping_mul(sign);
            }
        }
    }
    // character literal
    if i < b.len() && b[i] == b'\'' {
        let c = if i + 1 < b.len() { b[i + 1] as i32 } else { 0 };
        return sign.wrapping_mul(c);
    }
    // decimal
    let mut val: i32 = 0;
    loop {
        if i >= b.len() {
            return val.wrapping_mul(sign);
        }
        let c = b[i];
        i += 1;
        if !c.is_ascii_digit() {
            return val.wrapping_mul(sign);
        }
        val = val.wrapping_mul(10).wrapping_add((c - b'0') as i32);
    }
}

pub fn q_atof(s: &str) -> f32 {
    let b = s.as_bytes();
    let mut i = 0usize;
    while i < b.len() && b[i] == b' ' {
        i += 1;
    }
    if i >= b.len() {
        return 0.0;
    }
    let mut sign: f64 = 1.0;
    if b[i] == b'-' {
        sign = -1.0;
        i += 1;
    }
    // hex
    if i + 1 < b.len() && b[i] == b'0' && (b[i + 1] == b'x' || b[i + 1] == b'X') {
        i += 2;
        let mut val: f64 = 0.0;
        loop {
            if i >= b.len() {
                return (val * sign) as f32;
            }
            let c = b[i];
            i += 1;
            if c.is_ascii_digit() {
                val = val * 16.0 + (c - b'0') as f64;
            } else if (b'a'..=b'f').contains(&c) {
                val = val * 16.0 + (c - b'a') as f64 + 10.0;
            } else if (b'A'..=b'F').contains(&c) {
                val = val * 16.0 + (c - b'A') as f64 + 10.0;
            } else {
                return (val * sign) as f32;
            }
        }
    }
    // character literal
    if i < b.len() && b[i] == b'\'' {
        let c = if i + 1 < b.len() { b[i + 1] } else { 0 };
        return (sign * c as f64) as f32;
    }
    // decimal
    let mut val: f64 = 0.0;
    let mut decimal: i64 = -1;
    let mut total: i64 = 0;
    loop {
        if i >= b.len() {
            break;
        }
        let c = b[i];
        i += 1;
        if c == b'.' {
            decimal = total;
            continue;
        }
        if !c.is_ascii_digit() {
            break;
        }
        val = val * 10.0 + (c - b'0') as f64;
        total += 1;
    }
    if decimal == -1 {
        return (val * sign) as f32;
    }
    while total > decimal {
        val /= 10.0;
        total -= 1;
    }
    (val * sign) as f32
}

/// `matchpattern_with_separator(name, pattern, false, "", false)`:
/// case-sensitive `*`/`?` glob (empty separators, `*` may match empty).
pub fn match_pattern(name: &str, pattern: &str) -> bool {
    let s = name.as_bytes();
    let p = pattern.as_bytes();
    // classic two-pointer wildcard match with backtracking on '*'
    let (mut si, mut pi) = (0usize, 0usize);
    let (mut star_pi, mut star_si): (Option<usize>, usize) = (None, 0);
    while si < s.len() {
        if pi < p.len() && (p[pi] == b'?' || p[pi] == s[si]) {
            si += 1;
            pi += 1;
        } else if pi < p.len() && p[pi] == b'*' {
            star_pi = Some(pi);
            star_si = si;
            pi += 1;
        } else if let Some(sp) = star_pi {
            pi = sp + 1;
            star_si += 1;
            si = star_si;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == b'*' {
        pi += 1;
    }
    pi == p.len()
}

// ---------------------------------------------------------------------------
// Console / cmd host dependency (Msg/MsgDev, Cmd_Exists, Cmd_AddCommand)
// ---------------------------------------------------------------------------

pub trait ConsoleHost {
    /// `Cmd_Exists(name)`
    fn cmd_exists(&self, name: &str) -> bool;
    /// `Msg(...)` / `MsgDev(...)` output fragment.
    fn msg(&mut self, text: &str);
    /// `Cmd_AddCommand(name, fn, desc)`
    fn add_command(&mut self, name: &str, desc: &str);
}

/// Host that does nothing (`cmd_exists` == false) — plain core use.
#[derive(Debug, Default)]
pub struct NoopHost;

impl ConsoleHost for NoopHost {
    fn cmd_exists(&self, _name: &str) -> bool {
        false
    }
    fn msg(&mut self, _text: &str) {}
    fn add_command(&mut self, _name: &str, _desc: &str) {}
}

// ---------------------------------------------------------------------------
// convar_t (crtlib.h). The first five fields are the part shared with the
// gamedll-facing `cvar_t` (cvardef.h); for CVAR_EXTDLL vars the engine-side
// fields (integer/modified/reset/latched) do not exist in the DLL struct
// and are never maintained by the C code — mirrored here by skipping their
// updates on every dll path.
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct Cvar {
    pub name: String,
    pub string: String,
    pub flags: i32,
    pub value: f32,
    pub integer: i32,
    pub modified: bool,
    pub reset_string: String,
    pub latched_string: Option<String>,
    pub description: Option<String>,
}

impl Cvar {
    /// Mirrors allocation in `Cvar_Get`: value/integer parsed from string,
    /// reset_string == initial value, modified = true.
    pub fn new(name: &str, string: &str, flags: i32, description: Option<&str>) -> Self {
        Cvar {
            name: name.to_string(),
            string: string.to_string(),
            flags,
            value: q_atof(string),
            integer: q_atoi(string),
            modified: true,
            reset_string: string.to_string(),
            latched_string: None,
            description: description.map(|d| d.to_string()),
        }
    }

    pub fn is_extdll(&self) -> bool {
        self.flags & CVAR_EXTDLL != 0
    }
}

/// Commands registered by `Cvar_Init` (name, description).
pub const INIT_COMMANDS: &[(&str, &str)] = &[
    ("toggle", "toggles a console variable's value (use for more info)"),
    ("set", "create or change the value of a console variable"),
    ("sets", "create or change the value of a serverinfo variable"),
    ("setu", "create or change the value of a userinfo variable"),
    ("setinfo", "create or change the value of a userinfo variable"),
    ("setp", "create or change the value of a physicinfo variable"),
    ("setr", "create or change the value of a renderinfo variable"),
    ("setgl", "create or change the value of a opengl variable"),
    (
        "seta",
        "create or change the value of a console variable that will be saved to config.cfg",
    ),
    ("reset", "reset any type of variable to initial value"),
    ("latch", "apply latched values"),
    ("vidlatch", "apply latched values for video subsystem"),
    (
        "cvarlist",
        "display all console variables beginning with the specified prefix",
    ),
    (
        "unsetall",
        "reset all console variables to their default values",
    ),
    ("@unlink", "unlink static cvars defined in gamedll"),
];

fn key_of(name: &str) -> String {
    // Q_stricmp is ASCII-oriented.
    name.to_ascii_lowercase()
}

/// `Cvar_ValidateString`: no `\`/`;` in names (values exempt), never `"`.
pub fn validate_string(s: &str, isvalue: bool) -> bool {
    if !isvalue && s.contains('\\') {
        return false;
    }
    if s.contains('"') {
        return false;
    }
    if !isvalue && s.contains(';') {
        return false;
    }
    true
}

/// CVAR_PRINTABLEONLY cleanup from Cvar_Set2/Cvar_DirectSet: drop bytes
/// < 32, fall back to "default" when nothing is left.
fn printable_only(s: &str) -> String {
    let out: String = s.chars().filter(|&c| (c as u32) >= 32).collect();
    if out.is_empty() {
        "default".to_string()
    } else {
        out
    }
}

// ---------------------------------------------------------------------------
// CvarSystem — the registry. `map` keyed by ASCII-lowercased name (find is
// case-insensitive); `order` holds the stored names sorted by strcmp,
// exactly like the C linked list maintained by Cvar_Get.
// ---------------------------------------------------------------------------

#[derive(Debug, Default)]
pub struct CvarSystem {
    map: HashMap<String, Cvar>,
    order: Vec<String>,
    registered_commands: Vec<String>,
}

impl CvarSystem {
    pub fn new() -> Self {
        CvarSystem {
            map: HashMap::new(),
            order: Vec::new(),
            registered_commands: Vec::new(),
        }
    }

    /// Names of commands `init` registered via the host (Cvar_Init's
    /// Cmd_AddCommand calls), in registration order.
    pub fn registered_commands(&self) -> &[String] {
        &self.registered_commands
    }

    /// Stored names in list order (`Cvar_GetList` traversal).
    pub fn names(&self) -> &[String] {
        &self.order
    }

    pub fn len(&self) -> usize {
        self.order.len()
    }

    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    /// `Cvar_FindVar` — case-insensitive.
    pub fn find(&self, name: &str) -> Option<&Cvar> {
        self.map.get(&key_of(name))
    }

    fn cvar_mut(&mut self, name: &str) -> Option<&mut Cvar> {
        self.map.get_mut(&key_of(name))
    }

    fn insert_sorted(&mut self, cvar: Cvar) {
        let name = cvar.name.clone();
        let pos = match self.order.binary_search(&name) {
            Ok(p) => p,
            Err(p) => p,
        };
        self.order.insert(pos, name);
        self.map.insert(key_of(&cvar.name), cvar);
    }

    fn remove_by_name(&mut self, name: &str) -> Option<Cvar> {
        let removed = self.map.remove(&key_of(name))?;
        if let Some(pos) = self.order.iter().position(|n| n == &removed.name) {
            self.order.remove(pos);
        }
        Some(removed)
    }

    /// `Cvar_VariableValue`
    pub fn variable_value(&self, name: &str) -> f32 {
        self.find(name).map(|v| v.value).unwrap_or(0.0)
    }

    /// `Cvar_VariableInteger`
    pub fn variable_integer(&self, name: &str) -> i32 {
        self.find(name).map(|v| v.integer).unwrap_or(0)
    }

    /// `Cvar_VariableString` ("" when missing, like C).
    pub fn variable_string(&self, name: &str) -> &str {
        self.find(name).map(|v| v.string.as_str()).unwrap_or("")
    }

    /// Set the `modified` flag on the `@userinfo`/`@physinfo`/`@serverinfo`/
    /// `@renderinfo` sentinel cvars per the changed var's flags. C
    /// dereferences the sentinel pointers unconditionally (valid only
    /// after Cvar_Init); here a missing sentinel is skipped.
    fn mark_info_modified(&mut self, flags: i32) {
        if flags & CVAR_USERINFO != 0 {
            if let Some(c) = self.cvar_mut("@userinfo") {
                c.modified = true;
            }
        }
        if flags & CVAR_PHYSICINFO != 0 {
            if let Some(c) = self.cvar_mut("@physinfo") {
                c.modified = true;
            }
        }
        if flags & CVAR_SERVERINFO != 0 {
            if let Some(c) = self.cvar_mut("@serverinfo") {
                c.modified = true;
            }
        }
        if flags & CVAR_RENDERINFO != 0 {
            if let Some(c) = self.cvar_mut("@renderinfo") {
                c.modified = true;
            }
        }
    }

    /// `Cvar_LookupVars`. `checkbit == 0` iterates all cvars; with
    /// `buffer == Some(_)` the callback's third argument is that buffer
    /// (opaque passthrough in C), otherwise it is the description:
    /// "game cvar" for CVAR_EXTDLL, else the description, else "user cvar".
    pub fn lookup_vars(
        &self,
        checkbit: i32,
        buffer: Option<&str>,
        callback: &mut dyn FnMut(&str, &str, &str),
    ) {
        for name in &self.order {
            let cvar = &self.map[&key_of(name)];
            if checkbit != 0 && (cvar.flags & checkbit) == 0 {
                continue;
            }
            if let Some(buf) = buffer {
                callback(&cvar.name, &cvar.string, buf);
            } else {
                let desc = if cvar.is_extdll() {
                    "game cvar"
                } else {
                    cvar.description.as_deref().unwrap_or("user cvar")
                };
                callback(&cvar.name, &cvar.string, desc);
            }
        }
    }

    /// `Cvar_Userinfo`/`Cvar_Serverinfo`/`Cvar_Physicinfo` (infostring.c):
    /// `\key\value` pairs for one info flag, `*`-keys rejected.
    pub fn info_string(&self, checkbit: i32) -> String {
        let mut out = String::new();
        self.lookup_vars(checkbit, Some(""), &mut |k, v, _| {
            if !k.starts_with('*') {
                out.push('\\');
                out.push_str(k);
                out.push('\\');
                out.push_str(v);
            }
        });
        out
    }

    /// `Cvar_Get`. Returns true when the cvar exists afterwards (created
    /// or pre-existing), false on validation failure / command clash.
    /// `value == None` means "0" (apply default).
    pub fn get(
        &mut self,
        host: &mut dyn ConsoleHost,
        var_name: &str,
        var_value: Option<&str>,
        flags: i32,
        var_desc: Option<&str>,
    ) -> bool {
        let mut value: &str = var_value.unwrap_or("0");

        // all broadcast cvars must pass this check
        if flags & (CVAR_USERINFO | CVAR_SERVERINFO | CVAR_PHYSICINFO) != 0 {
            if !validate_string(var_name, false) {
                host.msg(&format!("invalid info cvar name string {}\n", var_name));
                return false;
            }
            if !validate_string(value, true) {
                host.msg(&format!("invalid cvar value string: {}\n", value));
                value = "0"; // just apply default value
            }
        }

        // check for overlap with a command
        if host.cmd_exists(var_name) {
            host.msg(&format!("Cvar_Get: {} is a command\n", var_name));
            return false;
        }

        if self.find(var_name).is_some() {
            // fast check for short cvars
            if self.find(var_name).unwrap().is_extdll() {
                self.cvar_mut(var_name).unwrap().flags |= flags;
                return true;
            }

            {
                let cvar = self.cvar_mut(var_name).unwrap();
                // if the C code is now specifying a variable that the user
                // already set a value for, take the new value as reset
                if (cvar.flags & CVAR_USER_CREATED) != 0
                    && (flags & CVAR_USER_CREATED) == 0
                    && !value.is_empty()
                {
                    cvar.flags &= !CVAR_USER_CREATED;
                    cvar.reset_string = value.to_string();
                }
                cvar.flags |= flags;
                // only allow one non-empty reset string
                if cvar.reset_string.is_empty() {
                    cvar.reset_string = value.to_string();
                }
            }

            // if we have a latched string, take that value now
            let latched = self
                .cvar_mut(var_name)
                .unwrap()
                .latched_string
                .take();
            if let Some(s) = latched {
                self.set2(host, var_name, Some(&s), true);
            }

            if let Some(desc) = var_desc {
                self.cvar_mut(var_name).unwrap().description = Some(desc.to_string());
            }
            return true;
        }

        // allocate a new cvar (linked in alphanumerical order)
        let cvar = Cvar::new(var_name, value, flags, var_desc);
        self.insert_sorted(cvar);
        true
    }

    /// `Cvar_RegisterVariable`: adopt a gamedll-owned cvar_t. Returns true
    /// when the variable ends up registered.
    pub fn register_variable(&mut self, host: &mut dyn ConsoleHost, var: Cvar) -> bool {
        if let Some(existing) = self.find(&var.name) {
            if existing.is_extdll() {
                host.msg(&format!(
                    "Can't register variable {}, already defined\n",
                    var.name
                ));
                return false;
            }
            // take over the list slot, keep the existing string
            let existing_name = existing.name.clone();
            let existing_string = existing.string.clone();
            let mut var = var;
            var.string = existing_string;
            var.value = q_atof(&var.string);
            var.integer = q_atoi(&var.string);
            var.flags |= CVAR_EXTDLL;
            var.reset_string = var.string.clone();
            var.latched_string = None;
            let stored_name = var.name.clone();
            if let Some(pos) = self.order.iter().position(|n| n == &existing_name) {
                self.order[pos] = stored_name.clone();
            }
            self.map.insert(key_of(&stored_name), var);
            // case-only renames share the lowercase key; drop stale entry
            if key_of(&stored_name) != key_of(&existing_name) {
                self.map.remove(&key_of(&existing_name));
            }
            return true;
        }

        if host.cmd_exists(&var.name) {
            host.msg(&format!("Cvar_Register: {} is a command\n", var.name));
            return false;
        }

        // copy the value off, because future sets will free it (C);
        // in Rust the owned String already is that copy.
        let mut var = var;
        var.value = q_atof(&var.string);
        var.flags |= CVAR_EXTDLL; // all cvars passed this function are game cvars
        var.reset_string = var.string.clone();
        var.latched_string = None;
        self.insert_sorted(var);
        true
    }

    /// `Cvar_Set2`. Returns true when the cvar exists afterwards.
    /// `value == None`: reset_string ("0" for dll vars).
    pub fn set2(
        &mut self,
        host: &mut dyn ConsoleHost,
        var_name: &str,
        value: Option<&str>,
        force: bool,
    ) -> bool {
        if !validate_string(var_name, false) {
            host.msg(&format!("Invalid cvar name string: {}\n", var_name));
            return false;
        }

        let Some(existing) = self.find(var_name) else {
            // create it
            let flags = if force { 0 } else { CVAR_USER_CREATED };
            return self.get(host, var_name, value, flags, None);
        };
        let dll_variable = existing.is_extdll();
        let (cur_flags, cur_string, reset_string) = (
            existing.flags,
            existing.string.clone(),
            existing.reset_string.clone(),
        );

        let value_owned: String = match value {
            Some(v) => v.to_string(),
            None => {
                if dll_variable {
                    "0".to_string()
                } else {
                    reset_string
                }
            }
        };

        if value_owned == cur_string {
            return true;
        }

        // any latched values not allowed for game cvars
        let force = force || dll_variable;

        if !force {
            if cur_flags & (CVAR_READ_ONLY | CVAR_GLCONFIG) != 0 {
                host.msg(&format!("{} is read only.\n", var_name));
                return true;
            }
            if cur_flags & CVAR_INIT != 0 {
                host.msg(&format!("{} is write protected.\n", var_name));
                return true;
            }

            if cur_flags & (CVAR_LATCH | CVAR_LATCH_VIDEO) != 0 {
                let latched_now = self.find(var_name).unwrap().latched_string.clone();
                match &latched_now {
                    Some(lat) => {
                        if value_owned == *lat {
                            return true;
                        }
                        self.cvar_mut(var_name).unwrap().latched_string = None;
                    }
                    None => {
                        if value_owned == cur_string {
                            return true;
                        }
                    }
                }

                if (cur_flags & CVAR_LATCH) != 0
                    && self.variable_integer("host_serverstate") != 0
                {
                    host.msg(&format!(
                        "{} will be changed upon restarting.\n",
                        var_name
                    ));
                    self.cvar_mut(var_name).unwrap().latched_string =
                        Some(value_owned.clone());
                } else if (cur_flags & CVAR_LATCH_VIDEO) != 0 {
                    host.msg(&format!(
                        "{} will be changed upon restarting video.\n",
                        var_name
                    ));
                    self.cvar_mut(var_name).unwrap().latched_string =
                        Some(value_owned.clone());
                } else {
                    let cvar = self.cvar_mut(var_name).unwrap();
                    cvar.string = value_owned.clone();
                    cvar.value = q_atof(&cvar.string);
                    cvar.integer = q_atoi(&cvar.string);
                }

                self.cvar_mut(var_name).unwrap().modified = true;
                return true;
            }

            if (cur_flags & CVAR_CHEAT) != 0 && self.variable_integer("sv_cheats") == 0 {
                host.msg(&format!("{} is cheat protected.\n", var_name));
                return true;
            }
        } else if !dll_variable {
            self.cvar_mut(var_name).unwrap().latched_string = None;
        }

        // CVAR_PRINTABLEONLY: strip unprintable, "default" if empty
        let psz_value: String = if cur_flags & CVAR_PRINTABLEONLY != 0 {
            printable_only(&value_owned)
        } else {
            value_owned
        };

        if psz_value == cur_string {
            return true;
        }

        self.mark_info_modified(cur_flags);

        let cvar = self.cvar_mut(var_name).unwrap();
        cvar.string = psz_value;
        cvar.value = q_atof(&cvar.string);
        if !dll_variable {
            cvar.integer = q_atoi(&cvar.string);
            cvar.modified = true;
        }
        true
    }

    /// `Cvar_Set` (force = true).
    pub fn set(&mut self, host: &mut dyn ConsoleHost, var_name: &str, value: &str) -> bool {
        self.set2(host, var_name, Some(value), true)
    }

    /// `Cvar_SetLatched` (force = false).
    pub fn set_latched(
        &mut self,
        host: &mut dyn ConsoleHost,
        var_name: &str,
        value: &str,
    ) -> bool {
        self.set2(host, var_name, Some(value), false)
    }

    /// `Cvar_FullSet`: unconditional replace of string + flags.
    pub fn full_set(
        &mut self,
        host: &mut dyn ConsoleHost,
        var_name: &str,
        value: &str,
        flags: i32,
    ) -> bool {
        let Some(existing) = self.find(var_name) else {
            return self.get(host, var_name, Some(value), flags, Some(""));
        };
        let dll_variable = existing.is_extdll();
        let old_flags = existing.flags;

        self.mark_info_modified(old_flags);

        let cvar = self.cvar_mut(var_name).unwrap();
        cvar.string = value.to_string();
        cvar.value = q_atof(&cvar.string);
        cvar.flags = flags;

        if dll_variable {
            return true; // below fields don't exist in cvar_t
        }
        let cvar = self.cvar_mut(var_name).unwrap();
        cvar.integer = q_atoi(&cvar.string);
        cvar.modified = true;
        true
    }

    /// `Cvar_DirectSet`: set by (already-resolved) name; refuses
    /// READ_ONLY/GLCONFIG/INIT/RENDERINFO/LATCH/LATCH_VIDEO and cheat
    /// cvars while cheats are off. Does not touch integer/modified (C
    /// behaviour). Returns false when refused / not found.
    pub fn direct_set(
        &mut self,
        host: &mut dyn ConsoleHost,
        var_name: &str,
        value: Option<&str>,
    ) -> bool {
        let Some(existing) = self.find(var_name) else {
            return false;
        };
        let cur_flags = existing.flags;
        let cur_string = existing.string.clone();

        let mut value: &str = value.unwrap_or("0");
        if !validate_string(value, true) {
            host.msg(&format!("Invalid cvar value string: {}\n", value));
            value = "0";
        }

        if cur_flags
            & (CVAR_READ_ONLY
                | CVAR_GLCONFIG
                | CVAR_INIT
                | CVAR_RENDERINFO
                | CVAR_LATCH
                | CVAR_LATCH_VIDEO)
            != 0
        {
            return false;
        }
        if (cur_flags & CVAR_CHEAT) != 0 && self.variable_integer("sv_cheats") == 0 {
            return false;
        }

        let psz_value: String = if cur_flags & CVAR_PRINTABLEONLY != 0 {
            printable_only(value)
        } else {
            value.to_string()
        };
        if psz_value == cur_string {
            return false;
        }

        self.mark_info_modified(cur_flags);
        let cvar = self.cvar_mut(var_name).unwrap();
        cvar.string = psz_value;
        cvar.value = q_atof(&cvar.string);
        true
    }

    /// `Cvar_SetFloat`: "%i" when integral, else "%f" (6 decimals).
    pub fn set_float(&mut self, host: &mut dyn ConsoleHost, var_name: &str, value: f32) {
        let s = if value == (value as i32) as f32 {
            format!("{}", value as i32)
        } else {
            format!("{:.6}", value)
        };
        self.set(host, var_name, &s);
    }

    /// `Cvar_Reset`
    pub fn reset(&mut self, host: &mut dyn ConsoleHost, var_name: &str) -> bool {
        self.set2(host, var_name, None, false)
    }

    /// Add/remove flag bits on an existing var (helpers for setu/setp/...).
    pub fn or_flags(&mut self, name: &str, flags: i32) -> bool {
        match self.cvar_mut(name) {
            Some(c) => {
                c.flags |= flags;
                true
            }
            None => false,
        }
    }

    /// disable-cheats computation shared by Cvar_SetCheatState/Cvar_Latched_f.
    fn cheats_disabled(&self) -> Option<bool> {
        let sv = self.find("sv_cheats")?;
        let mut disable = sv.integer == 0;
        if let Some(lat) = &sv.latched_string {
            disable = q_atoi(lat) == 0;
        }
        Some(disable)
    }

    /// One step of the cheat restore/apply dance for a single cvar
    /// (used by set_cheat_state and latched_f). Caller checked CHEAT.
    fn apply_cheat_state_to(
        &mut self,
        host: &mut dyn ConsoleHost,
        name: &str,
        disable_cheats: bool,
    ) {
        let Some(cvar) = self.find(name) else { return };
        let (flags, reset_string, string, latched) = (
            cvar.flags,
            cvar.reset_string.clone(),
            cvar.string.clone(),
            cvar.latched_string.clone(),
        );
        if disable_cheats {
            self.full_set(host, name, &reset_string, flags);
            // keep values in latched field
            if self.find(name).unwrap().latched_string.is_none() {
                self.cvar_mut(name).unwrap().latched_string = Some(string);
            }
        } else if let Some(lat) = latched {
            self.full_set(host, name, &lat, flags);
            self.cvar_mut(name).unwrap().latched_string = None;
        }
    }

    /// `Cvar_SetCheatState`. No-op when `sv_cheats` is absent (C ASSERTs).
    pub fn set_cheat_state(&mut self, host: &mut dyn ConsoleHost, force: bool) {
        let Some(mut disable_cheats) = self.cheats_disabled() else {
            return;
        };
        // when shutting down, restore all latched cvars before saving
        if force {
            disable_cheats = false;
        }
        let names = self.order.clone();
        for name in names {
            let Some(cvar) = self.find(&name) else { continue };
            if cvar.is_extdll() {
                continue; // can't process dll cvars
            }
            if (cvar.flags & CVAR_CHEAT) != 0 {
                self.apply_cheat_state_to(host, &name, disable_cheats);
            }
        }
    }

    /// `Cvar_Command`: print (argc==1) or set (argc>=2) the named cvar.
    /// Returns false when the cvar is not found.
    pub fn command(&mut self, host: &mut dyn ConsoleHost, args: &[&str]) -> bool {
        let Some(&name) = args.first() else {
            return false;
        };
        let Some(cvar) = self.find(name) else {
            return false;
        };
        let (flags, string, reset_string, stored_name) = (
            cvar.flags,
            cvar.string.clone(),
            cvar.reset_string.clone(),
            cvar.name.clone(),
        );
        if args.len() == 1 {
            if flags & (CVAR_INIT | CVAR_EXTDLL) != 0 {
                host.msg(&format!("{}: {}\n", stored_name, string));
            } else {
                host.msg(&format!(
                    "{}: {} ( ^3{}^7 )\n",
                    stored_name, string, reset_string
                ));
            }
            return true;
        }
        self.set2(host, name, Some(args[1]), false);
        true
    }

    /// `Cvar_Toggle_f`
    pub fn toggle_f(&mut self, host: &mut dyn ConsoleHost, args: &[&str]) {
        if args.len() != 2 {
            host.msg("Usage: toggle <variable>\n");
            return;
        }
        let v = self.variable_value(args[1]) as i32; // int truncates, like C
        let v = if v == 0 { 1 } else { 0 };
        let s = format!("{}", v);
        self.set2(host, args[1], Some(&s), false);
    }

    /// Body of `Cvar_Set_f` (argc check included).
    fn set_f_inner(&mut self, host: &mut dyn ConsoleHost, args: &[&str]) {
        if args.len() < 3 {
            host.msg("Usage: set <variable> <value>\n");
            return;
        }
        // C copies argv[2..] joined with spaces into an 80-byte buffer,
        // with the (buggy) length Q_strlen(argv+1) in the capacity check.
        let mut combined = String::new();
        let mut l = 0usize;
        for (i, arg) in args.iter().enumerate().skip(2) {
            let len = arg.len().saturating_sub(1);
            if l + len >= MAX_CMD_TOKENS - 2 {
                break;
            }
            combined.push_str(arg);
            if i != args.len() - 1 {
                combined.push(' ');
            }
            l += len;
        }
        self.set2(host, args[1], Some(&combined), false);
    }

    /// `Cvar_Set_f`
    pub fn set_f(&mut self, host: &mut dyn ConsoleHost, args: &[&str]) {
        self.set_f_inner(host, args);
    }

    /// `Cvar_SetU_f` (+ "setinfo")
    pub fn setu_f(&mut self, host: &mut dyn ConsoleHost, args: &[&str]) {
        if args.len() != 3 {
            host.msg("Usage: setu <variable> <value>\n");
            return;
        }
        self.set_f_inner(host, args);
        if self.or_flags(args[1], CVAR_USERINFO) {
            self.mark_info_modified(CVAR_USERINFO);
        }
    }

    /// `Cvar_SetP_f`
    pub fn setp_f(&mut self, host: &mut dyn ConsoleHost, args: &[&str]) {
        if args.len() != 3 {
            host.msg("Usage: setp <variable> <value>\n");
            return;
        }
        self.set_f_inner(host, args);
        if self.or_flags(args[1], CVAR_PHYSICINFO) {
            self.mark_info_modified(CVAR_PHYSICINFO);
        }
    }

    /// `Cvar_SetS_f`
    pub fn sets_f(&mut self, host: &mut dyn ConsoleHost, args: &[&str]) {
        if args.len() != 3 {
            host.msg("Usage: sets <variable> <value>\n");
            return;
        }
        self.set_f_inner(host, args);
        if self.or_flags(args[1], CVAR_SERVERINFO) {
            self.mark_info_modified(CVAR_SERVERINFO);
        }
    }

    /// `Cvar_SetA_f`
    pub fn seta_f(&mut self, host: &mut dyn ConsoleHost, args: &[&str]) {
        if args.len() < 3 {
            host.msg("Usage: seta <variable> <value> [<description>]\n");
            return;
        }
        self.set_f_inner(host, args);
        if self.or_flags(args[1], CVAR_ARCHIVE) {
            // cvars without description are not saved, so add description
            self.cvar_mut(args[1]).unwrap().description =
                Some("user archive cvar".to_string());
        }
    }

    /// `Cvar_SetR_f`
    pub fn setr_f(&mut self, host: &mut dyn ConsoleHost, args: &[&str]) {
        if args.len() != 3 {
            host.msg("Usage: setr <variable> <value>\n");
            return;
        }
        self.full_set(host, args[1], args[2], CVAR_RENDERINFO);
    }

    /// `Cvar_SetGL_f`
    pub fn setgl_f(&mut self, host: &mut dyn ConsoleHost, args: &[&str]) {
        if args.len() != 3 {
            host.msg("Usage: setgl <variable> <value>\n");
            return;
        }
        self.full_set(host, args[1], args[2], CVAR_GLCONFIG);
    }

    /// `Cvar_Reset_f`
    pub fn reset_f(&mut self, host: &mut dyn ConsoleHost, args: &[&str]) {
        if args.len() != 2 {
            host.msg("Usage: reset <variable>\n");
            return;
        }
        self.reset(host, args[1]);
    }

    /// Pure `Cvar_List_f` rendering (no host): `@`-prefixed system cvars
    /// are hidden but counted in the total; optional prefix or `*`/`?`
    /// pattern filter from argv[1].
    pub fn cvar_list_string(&self, partial: Option<&str>) -> String {
        let (partial, len, ispattern) = match partial {
            Some(p) => {
                let ispat = p.contains('*') || p.contains('?');
                (Some(p), p.len(), ispat)
            }
            None => (None, 0usize, false),
        };
        let mut out = String::new();
        let (mut i, mut j) = (0usize, 0usize);
        for name in &self.order {
            let var = &self.map[&key_of(name)];
            i += 1;
            if var.name.starts_with('@') {
                continue; // never shows system cvars
            }
            if len > 0 {
                let p = partial.unwrap();
                let hit = if ispattern {
                    match_pattern(&var.name, p)
                } else {
                    var.name.len() >= len && &var.name[..len] == p
                };
                if !hit {
                    continue;
                }
            }
            // flag columns (C emits one Msg per column; same bytes joined)
            let seg = |cond: bool, txt: &str, out: &mut String| {
                if cond {
                    out.push_str(txt);
                } else {
                    out.push(' ');
                }
            };
            seg(var.flags & CVAR_SERVERINFO != 0, "SV    ", &mut out);
            seg(var.flags & CVAR_USERINFO != 0, "USER  ", &mut out);
            seg(var.flags & CVAR_PHYSICINFO != 0, "PHYS  ", &mut out);
            seg(var.flags & CVAR_READ_ONLY != 0, "READ  ", &mut out);
            seg(var.flags & CVAR_INIT != 0, "INIT  ", &mut out);
            seg(var.flags & CVAR_ARCHIVE != 0, "ARCH  ", &mut out);
            seg(var.flags & CVAR_LATCH != 0, "LATCH ", &mut out);
            seg(var.flags & CVAR_LATCH_VIDEO != 0, "VIDEO ", &mut out);
            seg(var.flags & CVAR_GLCONFIG != 0, "OPENGL", &mut out);
            seg(var.flags & CVAR_CHEAT != 0, "CHEAT ", &mut out);
            let desc: &str = if var.is_extdll() {
                "game cvar"
            } else {
                // C printf("%s", NULL) prints "(null)" on glibc
                var.description.as_deref().unwrap_or("(null)")
            };
            out.push_str(&format!(" {} \"{}\" {}\n", var.name, var.string, desc));
            j += 1;
        }
        if len > 0 {
            let p = partial.unwrap();
            if ispattern {
                out.push_str(&format!("\n{} cvar{} matching \"{}\"\n\n", j, plural(j), p));
            } else {
                out.push_str(&format!(
                    "\n{} cvar{} beginning with \"{}\"\n\n",
                    j,
                    plural(j),
                    p
                ));
            }
        } else {
            out.push_str(&format!("\n{} cvar{}\n", j, plural(j)));
        }
        out.push_str(&format!("{} total cvars\n", i));
        out
    }

    /// `Cvar_List_f`
    pub fn list_f(&mut self, host: &mut dyn ConsoleHost, args: &[&str]) {
        let partial = if args.len() > 1 { Some(args[1]) } else { None };
        let text = self.cvar_list_string(partial);
        host.msg(&text);
    }

    /// `Cvar_Restart_f` ("unsetall"): drop user-created cvars, reset the
    /// rest to reset_string; READ_ONLY/GLCONFIG/INIT/RENDERINFO/EXTDLL
    /// cvars are left alone.
    pub fn restart_f(&mut self, host: &mut dyn ConsoleHost) {
        let names = self.order.clone();
        for name in names {
            let Some(cvar) = self.find(&name) else { continue };
            if cvar.flags
                & (CVAR_READ_ONLY
                    | CVAR_GLCONFIG
                    | CVAR_INIT
                    | CVAR_RENDERINFO
                    | CVAR_EXTDLL)
                != 0
            {
                continue;
            }
            if (cvar.flags & CVAR_USER_CREATED) != 0 {
                self.remove_by_name(&name);
                continue;
            }
            let reset = cvar.reset_string.clone();
            self.set(host, &name, &reset);
        }
    }

    /// `Cvar_Latched_f` ("latch"): apply LATCH latched values, then run
    /// the cheat restore/apply dance. No-op if `sv_cheats` absent (C ASSERT).
    pub fn latched_f(&mut self, host: &mut dyn ConsoleHost) {
        let Some(disable_cheats) = self.cheats_disabled() else {
            return;
        };
        let names = self.order.clone();
        for name in names {
            let Some(cvar) = self.find(&name) else { continue };
            if cvar.is_extdll() {
                continue;
            }
            let (flags, latched) = (cvar.flags, cvar.latched_string.clone());
            if (flags & CVAR_LATCH) != 0 {
                if let Some(lat) = latched {
                    self.full_set(host, &name, &lat, flags);
                    self.cvar_mut(&name).unwrap().latched_string = None;
                }
            }
            let still = self.find(&name).unwrap();
            if (still.flags & CVAR_CHEAT) != 0 {
                self.apply_cheat_state_to(host, &name, disable_cheats);
            }
        }
    }

    /// `Cvar_LatchedVideo_f` ("vidlatch")
    pub fn latched_video_f(&mut self, host: &mut dyn ConsoleHost) {
        let names = self.order.clone();
        for name in names {
            let Some(cvar) = self.find(&name) else { continue };
            if cvar.is_extdll() {
                continue;
            }
            let (flags, latched) = (cvar.flags, cvar.latched_string.clone());
            if (flags & CVAR_LATCH_VIDEO) != 0 {
                if let Some(lat) = latched {
                    self.full_set(host, &name, &lat, flags);
                    self.cvar_mut(&name).unwrap().latched_string = None;
                }
            }
        }
    }

    /// `Cvar_Unlink_f` ("@unlink"): drop all CVAR_EXTDLL cvars. Refused
    /// while the game is loaded. (C only frees the string of gamedll-owned
    /// structs; here the owned entry is removed entirely.)
    pub fn unlink_f(&mut self, host: &mut dyn ConsoleHost) {
        if self.variable_integer("host_gameloaded") != 0 {
            host.msg("Can't unlink cvars while game is loaded.\n");
            return;
        }
        let names = self.order.clone();
        for name in names {
            if self
                .find(&name)
                .map(|c| c.is_extdll())
                .unwrap_or(false)
            {
                self.remove_by_name(&name);
            }
        }
    }

    /// `Cvar_Unlink`: drop all CVAR_CLIENTDLL cvars. Refused while the
    /// client dll is loaded.
    pub fn unlink(&mut self, host: &mut dyn ConsoleHost) {
        if self.variable_integer("host_clientloaded") != 0 {
            host.msg("Can't unlink cvars while client is loaded.\n");
            return;
        }
        let names = self.order.clone();
        for name in names {
            if self
                .find(&name)
                .map(|c| c.flags & CVAR_CLIENTDLL != 0)
                .unwrap_or(false)
            {
                self.remove_by_name(&name);
            }
        }
    }

    /// Archive serialization (`Cvar_WriteVariables`, declared in crtlib.h
    /// but not defined in this snapshot — format reconstructed from the
    /// `seta` command semantics): one `seta "name" "value"` line per
    /// CVAR_ARCHIVE cvar that has a description ("cvars without
    /// description are not saved" — Cvar_SetA_f).
    pub fn write_variables(&self) -> String {
        let mut out = String::new();
        for name in &self.order {
            let cvar = &self.map[&key_of(name)];
            if (cvar.flags & CVAR_ARCHIVE) != 0 && cvar.description.is_some() {
                out.push_str(&format!("seta \"{}\" \"{}\"\n", cvar.name, cvar.string));
            }
        }
        out
    }

    /// `Cvar_Init`: clear the registry, create the four `@...info`
    /// sentinel cvars (only their `modified` flag is used), register the
    /// console commands with the host.
    pub fn init(&mut self, host: &mut dyn ConsoleHost) {
        self.map.clear();
        self.order.clear();
        self.registered_commands.clear();
        self.get(host, "@userinfo", Some("0"), CVAR_READ_ONLY, Some(""));
        self.get(host, "@physinfo", Some("0"), CVAR_READ_ONLY, Some(""));
        self.get(host, "@serverinfo", Some("0"), CVAR_READ_ONLY, Some(""));
        self.get(host, "@renderinfo", Some("0"), CVAR_READ_ONLY, Some(""));
        for &(cmd, desc) in INIT_COMMANDS {
            host.add_command(cmd, desc);
            self.registered_commands.push(cmd.to_string());
        }
    }
}

fn plural(j: usize) -> &'static str {
    if j > 1 {
        "s"
    } else {
        ""
    }
}

// ---------------------------------------------------------------------------
// Thread-local default system, mirroring the C globals (`cvar_vars`,
// `userinfo`, ...). Integrator drives it through `with_default`.
// ---------------------------------------------------------------------------

thread_local! {
    static DEFAULT_CVAR: RefCell<CvarSystem> = RefCell::new(CvarSystem::new());
}

pub fn with_default<R>(f: impl FnOnce(&mut CvarSystem) -> R) -> R {
    DEFAULT_CVAR.with(|d| f(&mut d.borrow_mut()))
}

pub fn default_init(host: &mut dyn ConsoleHost) {
    with_default(|s| s.init(host));
}

pub fn cvar_get(
    host: &mut dyn ConsoleHost,
    name: &str,
    value: Option<&str>,
    flags: i32,
    desc: Option<&str>,
) -> bool {
    with_default(|s| s.get(host, name, value, flags, desc))
}

pub fn cvar_set(host: &mut dyn ConsoleHost, name: &str, value: &str) -> bool {
    with_default(|s| s.set(host, name, value))
}

pub fn cvar_variable_value(name: &str) -> f32 {
    with_default(|s| s.variable_value(name))
}

pub fn cvar_variable_integer(name: &str) -> i32 {
    with_default(|s| s.variable_integer(name))
}

pub fn cvar_variable_string(name: &str) -> String {
    with_default(|s| s.variable_string(name).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[derive(Default)]
    struct TestHost {
        cmds: HashSet<String>,
        msgs: String,
        added: Vec<String>,
    }
    impl ConsoleHost for TestHost {
        fn cmd_exists(&self, name: &str) -> bool {
            self.cmds.contains(&key_of(name))
        }
        fn msg(&mut self, text: &str) {
            self.msgs.push_str(text);
        }
        fn add_command(&mut self, name: &str, _desc: &str) {
            self.cmds.insert(key_of(name));
            self.added.push(name.to_string());
        }
    }

    #[test]
    fn register_and_get() {
        let mut sys = CvarSystem::new();
        let mut host = TestHost::default();
        assert!(sys.get(&mut host, "sv_cheats", Some("0"), CVAR_CHEAT, Some("cheats")));
        assert!(sys.get(&mut host, "cl_name", Some("player"), CVAR_ARCHIVE, Some("name")));
        // case-insensitive find, like Q_stricmp
        assert_eq!(sys.variable_string("CL_NAME"), "player");
        assert_eq!(sys.variable_integer("sv_cheats"), 0);
        assert_eq!(sys.variable_value("nope"), 0.0);
        assert_eq!(sys.variable_string("nope"), "");
        // sorted (strcmp) order, like the C list
        assert_eq!(sys.names(), &["cl_name".to_string(), "sv_cheats".to_string()]);
        // set + typed access
        assert!(sys.set(&mut host, "cl_name", "hero"));
        assert_eq!(sys.find("cl_name").unwrap().reset_string, "player");
        sys.set_float(&mut host, "volume", 0.5);
        assert_eq!(sys.variable_string("volume"), "0.500000");
        assert!((sys.variable_value("volume") - 0.5).abs() < 1e-6);
        sys.set_float(&mut host, "volume", 2.0);
        assert_eq!(sys.variable_string("volume"), "2");
    }

    #[test]
    fn get_existing_or_flags_and_reset_once() {
        let mut sys = CvarSystem::new();
        let mut host = TestHost::default();
        sys.get(&mut host, "a", Some("1"), 0, None);
        sys.set(&mut host, "a", "99");
        // re-get with a new default: value kept, reset updated (empty before)
        sys.get(&mut host, "a", Some("5"), CVAR_LATCH, Some("d"));
        let c = sys.find("a").unwrap();
        assert_eq!(c.string, "99");
        assert_eq!(c.reset_string, "1"); // first reset wins (non-empty)
        assert_ne!(c.flags & CVAR_LATCH, 0);
        assert_eq!(c.description.as_deref(), Some("d"));
    }

    #[test]
    fn user_created_reset_and_restart() {
        let mut sys = CvarSystem::new();
        let mut host = TestHost::default();
        sys.init(&mut host);
        sys.set_latched(&mut host, "my_var", "x"); // creates USER_CREATED
        assert_ne!(
            sys.find("my_var").unwrap().flags & CVAR_USER_CREATED,
            0
        );
        // now C code registers a default: replaces reset, clears USER_CREATED
        sys.get(&mut host, "my_var", Some("def"), 0, None);
        let c = sys.find("my_var").unwrap();
        assert_eq!(c.flags & CVAR_USER_CREATED, 0);
        assert_eq!(c.reset_string, "def");
        assert_eq!(c.string, "x");
        // restart resets to default but keeps the var
        sys.restart_f(&mut host);
        assert_eq!(sys.variable_string("my_var"), "def");
        // pure user-created var is thrown out by unsetall
        sys.set_latched(&mut host, "temp_var", "y");
        sys.restart_f(&mut host);
        assert!(sys.find("temp_var").is_none());
        assert!(sys.find("my_var").is_some());
    }

    #[test]
    fn latch_and_video_latch() {
        let mut sys = CvarSystem::new();
        let mut host = TestHost::default();
        sys.init(&mut host);
        sys.get(&mut host, "host_serverstate", Some("1"), 0, None);
        sys.get(&mut host, "sv_cheats", Some("0"), 0, None);
        sys.get(&mut host, "r_mode", Some("0"), CVAR_LATCH_VIDEO, None);
        sys.get(&mut host, "sv_gravity", Some("800"), CVAR_LATCH, None);
        // latched while serverstate != 0
        sys.set_latched(&mut host, "sv_gravity", "400");
        assert_eq!(sys.variable_string("sv_gravity"), "800");
        assert_eq!(
            sys.find("sv_gravity").unwrap().latched_string.as_deref(),
            Some("400")
        );
        sys.latched_f(&mut host);
        assert_eq!(sys.variable_string("sv_gravity"), "400");
        assert!(sys.find("sv_gravity").unwrap().latched_string.is_none());
        // video latch applies immediately only via latched_video_f
        sys.set_latched(&mut host, "r_mode", "3");
        assert_eq!(sys.variable_string("r_mode"), "0");
        sys.latched_video_f(&mut host);
        assert_eq!(sys.variable_string("r_mode"), "3");
        // latched var with serverstate == 0 applies immediately
        sys.set(&mut host, "host_serverstate", "0");
        sys.set_latched(&mut host, "sv_gravity", "250");
        assert_eq!(sys.variable_string("sv_gravity"), "250");
    }

    #[test]
    fn cheat_protection_and_cheat_state() {
        let mut sys = CvarSystem::new();
        let mut host = TestHost::default();
        sys.init(&mut host);
        sys.get(&mut host, "sv_cheats", Some("0"), 0, None);
        sys.get(&mut host, "impulse101", Some("0"), CVAR_CHEAT, None);
        sys.set_latched(&mut host, "impulse101", "1"); // refused: cheats off
        assert_eq!(sys.variable_string("impulse101"), "0");
        sys.set(&mut host, "sv_cheats", "1"); // force set
        sys.set_latched(&mut host, "impulse101", "1");
        assert_eq!(sys.variable_string("impulse101"), "1");
        // disabling cheats restores reset value, keeps old in latched
        sys.set(&mut host, "sv_cheats", "0");
        sys.set_cheat_state(&mut host, false);
        assert_eq!(sys.variable_string("impulse101"), "0");
        assert_eq!(
            sys.find("impulse101").unwrap().latched_string.as_deref(),
            Some("1")
        );
        // re-enabling restores the latched value and clears the latch
        sys.set(&mut host, "sv_cheats", "1");
        sys.set_cheat_state(&mut host, false);
        assert_eq!(sys.variable_string("impulse101"), "1");
        assert!(sys.find("impulse101").unwrap().latched_string.is_none());
    }

    #[test]
    fn read_only_init_printable_direct() {
        let mut sys = CvarSystem::new();
        let mut host = TestHost::default();
        sys.get(&mut host, "ro", Some("x"), CVAR_READ_ONLY, None);
        sys.set_latched(&mut host, "ro", "y");
        assert_eq!(sys.variable_string("ro"), "x");
        sys.get(&mut host, "ini", Some("x"), CVAR_INIT, None);
        sys.set_latched(&mut host, "ini", "y");
        assert_eq!(sys.variable_string("ini"), "x");
        // force set bypasses read-only (Cvar_Set semantics)
        sys.set(&mut host, "ro", "y");
        assert_eq!(sys.variable_string("ro"), "y");
        // printableonly sanitizes and falls back to "default"
        sys.get(&mut host, "nm", Some("a"), CVAR_PRINTABLEONLY, None);
        sys.set(&mut host, "nm", "a\x01\x1fb");
        assert_eq!(sys.variable_string("nm"), "ab");
        sys.set(&mut host, "nm", "\x01\x02");
        assert_eq!(sys.variable_string("nm"), "default");
        // direct_set refuses read-only/latch/init and never updates integer
        assert!(!sys.direct_set(&mut host, "ro", Some("z")));
        sys.get(&mut host, "num", Some("1"), 0, None);
        assert!(sys.direct_set(&mut host, "num", Some("42")));
        assert_eq!(sys.variable_value("num"), 42.0);
        assert_eq!(sys.find("num").unwrap().integer, 1); // faithful C quirk
    }

    #[test]
    fn register_variable_extdll() {
        let mut sys = CvarSystem::new();
        let mut host = TestHost::default();
        sys.get(&mut host, "game_x", Some("engine"), 0, None);
        let mut v = Cvar::new("game_x", "dll", 0, Some("d"));
        v.modified = false;
        assert!(sys.register_variable(&mut host, v));
        let c = sys.find("game_x").unwrap();
        assert_eq!(c.string, "engine"); // existing string kept
        assert_ne!(c.flags & CVAR_EXTDLL, 0);
        // second registration refused
        assert!(!sys.register_variable(&mut host, Cvar::new("game_x", "z", 0, None)));
        // fresh extdll var; set2 forces and does not maintain integer
        assert!(sys.register_variable(
            &mut host,
            Cvar::new("game_y", "7", 0, None)
        ));
        sys.set_latched(&mut host, "game_y", "9");
        assert_eq!(sys.variable_string("game_y"), "9");
        assert_eq!(sys.find("game_y").unwrap().integer, 7);
        // unlink_f drops extdll vars when game not loaded
        sys.unlink_f(&mut host);
        assert!(sys.find("game_y").is_none());
        assert!(sys.find("game_x").is_none());
    }

    #[test]
    fn info_sentinels_and_info_string() {
        let mut sys = CvarSystem::new();
        let mut host = TestHost::default();
        sys.init(&mut host);
        assert_eq!(host.added.len(), INIT_COMMANDS.len());
        sys.get(&mut host, "cl_name", Some("bob"), CVAR_USERINFO, None);
        sys.get(&mut host, "hostname", Some("srv"), CVAR_SERVERINFO, None);
        // clear sentinel flags, then change a userinfo var via setu
        for n in ["@userinfo", "@serverinfo"] {
            sys.cvar_mut(n).unwrap().modified = false;
        }
        sys.setu_f(&mut host, &["setu", "cl_name", "alice"]);
        assert!(sys.find("@userinfo").unwrap().modified);
        assert!(!sys.find("@serverinfo").unwrap().modified);
        sys.sets_f(&mut host, &["sets", "hostname", "eu"]);
        assert!(sys.find("@serverinfo").unwrap().modified);
        assert_eq!(sys.info_string(CVAR_USERINFO), "\\cl_name\\alice");
        assert_eq!(sys.info_string(CVAR_SERVERINFO), "\\hostname\\eu");
    }

    #[test]
    fn console_commands_and_list() {
        let mut sys = CvarSystem::new();
        let mut host = TestHost::default();
        sys.init(&mut host);
        sys.get(&mut host, "sv_cheats", Some("0"), CVAR_CHEAT, Some("cheats"));
        sys.get(&mut host, "volume", Some("0.5"), CVAR_ARCHIVE, Some("vol"));
        // command print form
        assert!(sys.command(&mut host, &["volume"]));
        assert!(host.msgs.contains("volume: 0.5 ( ^30.5^7 )"));
        host.msgs.clear();
        assert!(!sys.command(&mut host, &["missing"]));
        // toggle (sv_cheats itself is CVAR_CHEAT-blocked while cheats are
        // off — faithful C behaviour — so toggle a plain var instead)
        sys.get(&mut host, "flag", Some("0"), 0, None);
        sys.toggle_f(&mut host, &["toggle", "flag"]);
        assert_eq!(sys.variable_string("flag"), "1");
        sys.toggle_f(&mut host, &["toggle", "flag"]);
        assert_eq!(sys.variable_string("flag"), "0");
        sys.toggle_f(&mut host, &["toggle"]);
        assert!(host.msgs.contains("Usage: toggle <variable>"));
        // set joins argv tail
        sys.set_f(&mut host, &["set", "greeting", "hello", "big", "world"]);
        assert_eq!(sys.variable_string("greeting"), "hello big world");
        // seta adds archive flag + description -> appears in archive output
        sys.seta_f(&mut host, &["seta", "my_opt", "42"]);
        let arch = sys.write_variables();
        assert!(arch.contains("seta \"volume\" \"0.5\""));
        assert!(arch.contains("seta \"my_opt\" \"42\""));
        // list: hidden @ sentinels, counted in total
        let list = sys.cvar_list_string(None);
        assert!(list.contains("volume \"0.5\" vol"));
        assert!(!list.contains("@userinfo \"0\""));
        assert!(list.ends_with(&format!("{} total cvars\n", sys.len())));
        // prefix + pattern filters
        let by_prefix = sys.cvar_list_string(Some("vol"));
        assert!(by_prefix.contains("beginning with \"vol\""));
        assert!(by_prefix.contains("1 cvar beginning"));
        let by_pat = sys.cvar_list_string(Some("v*e"));
        assert!(by_pat.contains("matching \"v*e\""));
        // reset_f restores reset_string
        sys.set(&mut host, "volume", "9");
        sys.reset_f(&mut host, &["reset", "volume"]);
        assert_eq!(sys.variable_string("volume"), "0.5");
    }

    #[test]
    fn validation_and_cmd_clash() {
        let mut sys = CvarSystem::new();
        let mut host = TestHost::default();
        host.cmds.insert("quit".to_string());
        assert!(!sys.get(&mut host, "quit", Some("1"), 0, None));
        assert!(!sys.get(&mut host, "bad;name", Some("1"), CVAR_USERINFO, None));
        assert!(sys.get(&mut host, "okname", Some("a;b"), CVAR_USERINFO, None)); // value exempt from ';'
        assert!(!sys.set2(&mut host, "bad\"name", Some("1"), true));
        assert!(!validate_string("a\\b", false));
        assert!(validate_string("a\\b", true));
        assert!(!validate_string("a\"b", true));
    }

    #[test]
    fn q_numbers() {
        assert_eq!(q_atoi("0x1f"), 31);
        assert_eq!(q_atoi("-12xyz"), -12);
        assert_eq!(q_atoi("  7"), 7);
        assert_eq!(q_atoi("'A"), 65);
        assert_eq!(q_atoi("abc"), 0);
        assert_eq!(q_atof("1.5"), 1.5);
        assert_eq!(q_atof("-0.25"), -0.25);
        assert_eq!(q_atof("0x10"), 16.0);
        assert_eq!(q_atof("2."), 2.0);
        assert!(match_pattern("volume", "v*e"));
        assert!(match_pattern("volume", "v?l*"));
        assert!(!match_pattern("volume", "v*x"));
    }

    #[test]
    fn lookup_vars_modes() {
        let mut sys = CvarSystem::new();
        let mut host = TestHost::default();
        sys.get(&mut host, "a", Some("1"), 0, None);
        sys.get(&mut host, "b", Some("2"), CVAR_ARCHIVE, Some("bee"));
        let mut seen: Vec<(String, String, String)> = Vec::new();
        sys.lookup_vars(0, None, &mut |k, v, d| {
            seen.push((k.into(), v.into(), d.into()))
        });
        assert_eq!(seen[0].2, "user cvar"); // no description
        assert_eq!(seen[1].2, "bee");
        seen.clear();
        sys.lookup_vars(CVAR_ARCHIVE, Some("BUF"), &mut |k, v, d| {
            seen.push((k.into(), v.into(), d.into()))
        });
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0].2, "BUF"); // buffer passthrough mode
    }

    #[test]
    fn thread_local_default() {
        let mut host = NoopHost;
        default_init(&mut host);
        assert!(cvar_set(&mut host, "td_var", "3.5"));
        assert_eq!(cvar_variable_string("td_var"), "3.5");
        assert!((cvar_variable_value("td_var") - 3.5).abs() < 1e-6);
    }
}
