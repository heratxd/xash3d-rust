//! Port of `xash3d/engine/common/net_encode.c` (2016 lines) + `net_encode.h` (124 lines):
//! delta-compression of network messages (usercmd / event / movevars / clientdata /
//! weapon_data / entity_state) over a bit buffer, exactly as in C (1 changed-bit per
//! field, LSB-first bits, signed ints = low `n-1` bits + sign bit last, delta tables
//! parsed from `delta.lst`, table sync via `svc_deltatable`).
//!
//! Deviation from W0-B016 (`net_buffer`): this crate carries its own *subset*
//! `Sizebuf` (only the BF_* routines `net_encode.c` calls), marked `dedup` — the
//! integrator must merge it with the real `net_buffer` port.
//!
//! The C engine works on raw struct pointers (`(byte*)from + offset`). The Rust port
//! works on byte slices (`from: &[u8]`, `to: &mut [u8]`) with the offsets taken from
//! the `#[repr(C)]` mirror structs below via `offset_of!`, which is the same byte
//! layout. Engine globals (`host.features`, `GI->max_edicts`,
//! `clgame.maxEntities`, `Host_Error`/`Sys_Error`/`MsgDev`) become parameters /
//! `Err(..)` / `panic!` (Sys_Error analogues) — see SUMMARY.md NEEDS.
//! `delta.lst` is read from the filesystem via `delta_load_file` /
//! `DeltaState::Delta_InitFromFile` (C: `FS_LoadFile(DELTA_PATH)`).

#![allow(non_snake_case, non_upper_case_globals, non_camel_case_types, dead_code)]

// ---------------------------------------------------------------------------
// Local C type aliases (integrator: dedup with common types)
// ---------------------------------------------------------------------------
/// C `typedef unsigned char byte` — dedup.
pub type byte = u8;
/// C `typedef unsigned short word` — dedup.
pub type word = u16;
/// C `typedef unsigned int uint` — dedup.
pub type uint = u32;
/// C `typedef enum { false, true } qboolean` — int-sized in C, so `i32` here (layout!).
/// dedup (note: W0-B007 ported it as `bool`; the skeleton must pick one).
pub type qboolean = i32;
/// C `typedef float vec_t` — dedup.
pub type vec_t = f32;
/// C `typedef vec_t vec3_t[3]` — dedup.
pub type vec3_t = [vec_t; 3];

/// C `color24` from `common/const.h` — dedup.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Color24 {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}
pub type color24 = Color24;

/// `MAX_PHYSINFO_STRING` (pm_info.h) — dedup.
pub const MAX_PHYSINFO_STRING: usize = 256;
/// `MAX_SYSPATH` = PATH_MAX (common.h) — internal cap of BF_ReadStringExt, dedup.
pub const MAX_SYSPATH: usize = 4096;
/// `ENGINE_WRITE_LARGE_COORD` (common/engine_features.h) — dedup.
pub const ENGINE_WRITE_LARGE_COORD: u32 = 1 << 0;
/// `svc_deltatable` (protocol.h) — dedup.
pub const svc_deltatable: u8 = 14;
/// `svc_deltamovevars` (protocol.h) — dedup.
pub const svc_deltamovevars: u8 = 44;
/// `MAX_WEAPON_BITS` (protocol.h) — dedup.
pub const MAX_WEAPON_BITS: i32 = 5;
/// `ENTITY_NORMAL` (entity_state.h) — dedup.
pub const ENTITY_NORMAL: i32 = 1 << 0;
/// `ENTITY_BEAM` (entity_state.h) — dedup.
pub const ENTITY_BEAM: i32 = 1 << 1;

// ---------------------------------------------------------------------------
// DT_* flags (net_encode.h)
// ---------------------------------------------------------------------------
pub const DT_BYTE: i32 = 1 << 0;
pub const DT_SHORT: i32 = 1 << 1;
pub const DT_FLOAT: i32 = 1 << 2;
pub const DT_INTEGER: i32 = 1 << 3;
pub const DT_ANGLE: i32 = 1 << 4;
pub const DT_TIMEWINDOW_8: i32 = 1 << 5;
pub const DT_TIMEWINDOW_BIG: i32 = 1 << 6;
pub const DT_STRING: i32 = 1 << 7;
pub const DT_SIGNED: i32 = 1 << 8;

/// `CUSTOM_NONE` (anonymous enum in net_encode.h).
pub const CUSTOM_NONE: i32 = 0;
/// `CUSTOM_SERVER_ENCODE` — keyword "gamedll" in delta.lst.
pub const CUSTOM_SERVER_ENCODE: i32 = 1;
/// `CUSTOM_CLIENT_ENCODE` — keyword checked in code is "clientdll" (header comment says "client").
pub const CUSTOM_CLIENT_ENCODE: i32 = 2;

/// `DELTA_PATH` (net_encode.c).
pub const DELTA_PATH: &str = "delta.lst";

// ---------------------------------------------------------------------------
// Sizebuf — minimal subset of net_buffer.h/.c used by net_encode.c.
// integrator: dedup with the W0-B016 net_buffer port (same semantics).
// Bits are LSB-first; signed ints put the magnitude in the low n-1 bits and the
// sign bit last (bit-compatible with raw ints in the buffer, as in C).
// ---------------------------------------------------------------------------
#[derive(Debug)]
pub struct Sizebuf<'a> {
    pub b_overflow: bool,
    pub p_debug_name: Option<&'a str>,
    pub p_data: &'a mut [u8],
    pub i_cur_bit: i32,
    pub n_data_bits: i32,
}
pub type sizebuf_t<'a> = Sizebuf<'a>;

impl<'a> Sizebuf<'a> {
    /// `BF_InitExt(bf, name, data, bytes, -1)`.
    pub fn new(p_data: &'a mut [u8], p_debug_name: Option<&'a str>) -> Self {
        let n_data_bits = (p_data.len() as i32) << 3;
        Sizebuf { b_overflow: false, p_debug_name, p_data, i_cur_bit: 0, n_data_bits }
    }
    /// `BF_Clear`.
    pub fn BF_Clear(&mut self) {
        self.i_cur_bit = 0;
        self.b_overflow = false;
    }
    /// `BF_SeekToBit`.
    pub fn BF_SeekToBit(&mut self, bit_pos: i32) {
        self.i_cur_bit = bit_pos;
    }
    /// `BF_GetNumBitsWritten`.
    pub fn bf_cur_bit(&self) -> i32 {
        self.i_cur_bit
    }
    /// `BF_CheckOverflow`: sticky flag (C `BF_Overflow(bf,0)` returns the flag).
    pub fn BF_CheckOverflow(&mut self) -> bool {
        if self.i_cur_bit > self.n_data_bits {
            self.b_overflow = true;
        }
        self.b_overflow
    }
    fn overflow_check(&mut self, n_bits: i32) -> bool {
        if self.i_cur_bit + n_bits > self.n_data_bits {
            self.b_overflow = true;
        }
        self.b_overflow
    }
    /// `BF_WriteOneBit`. On overflow the cursor does not move (C).
    pub fn BF_WriteOneBit(&mut self, value: i32) {
        if !self.overflow_check(1) {
            let byte = (self.i_cur_bit >> 3) as usize;
            let bit = (self.i_cur_bit & 7) as u32;
            if value != 0 {
                self.p_data[byte] |= 1 << bit;
            } else {
                self.p_data[byte] &= !(1u8 << bit);
            }
            self.i_cur_bit += 1;
        }
    }
    /// `BF_WriteUBitLongExt(..., true)` == `BF_WriteUBitLong` macro.
    /// Whole write is dropped and cursor clamped to the end on overflow (C).
    pub fn BF_WriteUBitLong(&mut self, data: u32, numbits: i32) {
        self.BF_WriteUBitLongExt(data, numbits, true);
    }
    pub fn BF_WriteUBitLongExt(&mut self, mut data: u32, numbits: i32, _b_check_range: bool) {
        if numbits < 0 || numbits > 32 {
            self.b_overflow = true;
            self.i_cur_bit = self.n_data_bits;
            return;
        }
        if self.i_cur_bit + numbits > self.n_data_bits || self.b_overflow {
            self.b_overflow = true;
            self.i_cur_bit = self.n_data_bits;
            return;
        }
        for _ in 0..numbits {
            let byte = (self.i_cur_bit >> 3) as usize;
            let bit = (self.i_cur_bit & 7) as u32;
            if data & 1 != 0 {
                self.p_data[byte] |= 1 << bit;
            } else {
                self.p_data[byte] &= !(1u8 << bit);
            }
            data >>= 1;
            self.i_cur_bit += 1;
        }
    }
    /// `BF_WriteSBitLong`: sign bit comes last.
    pub fn BF_WriteSBitLong(&mut self, data: i32, numbits: i32) {
        assert!(numbits >= 1, "BF_WriteSBitLong: numbits >= 1");
        if data < 0 {
            self.BF_WriteUBitLongExt(0x8000_0000u32.wrapping_add(data as u32), numbits - 1, false);
            self.BF_WriteOneBit(1);
        } else {
            self.BF_WriteUBitLong(data as u32, numbits - 1);
            self.BF_WriteOneBit(0);
        }
    }
    /// `BF_WriteBitLong`.
    pub fn BF_WriteBitLong(&mut self, data: u32, numbits: i32, b_signed: bool) {
        if b_signed {
            self.BF_WriteSBitLong(data as i32, numbits);
        } else {
            self.BF_WriteUBitLong(data, numbits);
        }
    }
    /// `BF_WriteBitAngle` (fmod clamp, then quantize).
    pub fn BF_WriteBitAngle(&mut self, f_angle: f32, numbits: i32) {
        let mut f_angle = f_angle % 360.0f32;
        if f_angle < 0.0 {
            f_angle += 360.0f32;
        }
        let shift: u64 = if numbits >= 64 { u64::MAX } else { 1u64 << (numbits as u32) };
        let mask: u64 = shift.wrapping_sub(1);
        let d = ((f_angle * shift as f32) / 360.0f32) as i64;
        let d = (d as u64 & mask) as u32;
        self.BF_WriteUBitLong(d, numbits);
    }
    /// `BF_WriteChar` = SBitLong 8.
    pub fn BF_WriteChar(&mut self, val: i32) {
        self.BF_WriteSBitLong(val, 8);
    }
    /// `BF_WriteByte` = UBitLong 8.
    pub fn BF_WriteByte(&mut self, val: i32) {
        self.BF_WriteUBitLong(val as u32, 8);
    }
    /// `BF_WriteWord` = UBitLong 16.
    pub fn BF_WriteWord(&mut self, val: i32) {
        self.BF_WriteUBitLong(val as u32, 16);
    }
    /// `BF_WriteFloat`: C writes the little-endian bits (`LittleFloat` + `BF_WriteBits`),
    /// identical bit stream to UBitLong(bits, 32) LSB-first.
    pub fn BF_WriteFloat(&mut self, val: f32) {
        self.BF_WriteUBitLong(val.to_bits(), 32);
    }
    /// `BF_WriteString`: writes signed chars up to and including the first NUL;
    /// `None` writes a single NUL. Rust guard: a slice without NUL gets one appended.
    pub fn BF_WriteString(&mut self, p_str: Option<&[u8]>) -> bool {
        match p_str {
            Some(bytes) => {
                if bytes.is_empty() {
                    self.BF_WriteChar(0);
                } else {
                    let mut terminated = false;
                    for &b in bytes {
                        self.BF_WriteChar(b as i8 as i32);
                        if b == 0 {
                            terminated = true;
                            break;
                        }
                    }
                    if !terminated {
                        self.BF_WriteChar(0);
                    }
                }
            }
            None => self.BF_WriteChar(0),
        }
        !self.b_overflow
    }
    /// `BF_ReadOneBit`. On overflow returns 0 and cursor does not move (C).
    pub fn BF_ReadOneBit(&mut self) -> i32 {
        if !self.overflow_check(1) {
            let byte = (self.i_cur_bit >> 3) as usize;
            let value = self.p_data[byte] & (1u8 << (self.i_cur_bit & 7));
            self.i_cur_bit += 1;
            return if value != 0 { 1 } else { 0 };
        }
        0
    }
    /// `BF_ReadUBitLong`, incl. the C quirk: an 8-bit read with <8 bits left
    /// returns 0 without overflow flag or cursor move (used at end of message).
    pub fn BF_ReadUBitLong(&mut self, numbits: i32) -> u32 {
        if numbits == 8 {
            let left = self.n_data_bits - self.i_cur_bit;
            if left >= 0 && left < 8 {
                return 0;
            }
        }
        if numbits < 0 || numbits > 32 || self.i_cur_bit + numbits > self.n_data_bits {
            self.b_overflow = true;
            self.i_cur_bit = self.n_data_bits;
            return 0;
        }
        let mut ret: u32 = 0;
        for i in 0..numbits {
            let pos = self.i_cur_bit + i;
            let byte = (pos >> 3) as usize;
            if (self.p_data[byte] >> (pos & 7)) & 1 != 0 {
                ret |= 1u32 << i;
            }
        }
        self.i_cur_bit += numbits;
        ret
    }
    /// `BF_ReadSBitLong`: low n-1 bits, then sign bit.
    pub fn BF_ReadSBitLong(&mut self, numbits: i32) -> i32 {
        let r = self.BF_ReadUBitLong(numbits - 1) as i64;
        let sign = self.BF_ReadOneBit();
        let half: i64 = if numbits - 1 >= 63 { i64::MAX } else { 1i64 << ((numbits - 1) as u32) };
        let v = if sign != 0 { -((half - r) as i64) } else { r };
        v as i32
    }
    /// `BF_ReadBitLong`.
    pub fn BF_ReadBitLong(&mut self, numbits: i32, b_signed: bool) -> u32 {
        if b_signed {
            self.BF_ReadSBitLong(numbits) as u32
        } else {
            self.BF_ReadUBitLong(numbits)
        }
    }
    /// `BF_ReadBitAngle`.
    pub fn BF_ReadBitAngle(&mut self, numbits: i32) -> f32 {
        let shift = (1u64 << (numbits as u32)) as f32;
        let i = self.BF_ReadUBitLong(numbits);
        let mut f_return = i as f32 * (360.0f32 / shift);
        if f_return < -180.0f32 {
            f_return += 360.0f32;
        } else if f_return > 180.0f32 {
            f_return -= 360.0f32;
        }
        f_return
    }
    /// `BF_ReadByte`.
    pub fn BF_ReadByte(&mut self) -> i32 {
        self.BF_ReadUBitLong(8) as i32
    }
    /// `BF_ReadWord`.
    pub fn BF_ReadWord(&mut self) -> i32 {
        self.BF_ReadUBitLong(16) as i32
    }
    /// `BF_ReadFloat`.
    pub fn BF_ReadFloat(&mut self) -> f32 {
        f32::from_bits(self.BF_ReadUBitLong(32))
    }
    /// `BF_ReadStringExt(bf, false)` raw-bytes form: `%` -> `.`, stops at NUL,
    /// capped at `MAX_SYSPATH - 1` chars (rest stays unread, as in C).
    pub fn BF_ReadStringExtBytes(&mut self, b_line: bool) -> Vec<u8> {
        let mut out: Vec<u8> = Vec::new();
        loop {
            let mut c = self.BF_ReadByte();
            if c == 0 {
                break;
            } else if b_line && c == b'\n' as i32 {
                break;
            }
            if c == b'%' as i32 {
                c = b'.' as i32;
            }
            out.push(c as u8);
            if out.len() >= MAX_SYSPATH - 1 {
                break;
            }
        }
        out
    }
    /// `BF_ReadString`.
    pub fn BF_ReadString(&mut self) -> Vec<u8> {
        self.BF_ReadStringExtBytes(false)
    }
    /// `BF_GetData`.
    pub fn BF_GetData(&self) -> &[u8] {
        self.p_data
    }
    /// Padded bytes written (`BF_GetNumBytesWritten`).
    pub fn bf_num_bytes_written(&self) -> i32 {
        (((self.i_cur_bit + 7) / 8) * 8) >> 3
    }
}

// ---------------------------------------------------------------------------
// Small C helpers (mathlib.h / common.c), dedup at integration.
// ---------------------------------------------------------------------------
/// `boundmax(num, high)` (mathlib.h).
pub fn boundmax(num: i32, high: i32) -> i32 {
    if num < high { num } else { high }
}
/// `boundmin(num, low)` (mathlib.h).
pub fn boundmin(num: i32, low: i32) -> i32 {
    if num >= low { num } else { low }
}
/// `bound(low, num, high)` (mathlib.h).
pub fn bound(low: i32, num: i32, high: i32) -> i32 {
    boundmin(boundmax(num, high), low)
}
/// `Q_rint(x)` (mathlib.h): round half away from zero, via truncation.
pub fn q_rint(x: f32) -> i32 {
    if x < 0.0 { (x - 0.5f32) as i32 } else { (x + 0.5f32) as i32 }
}
/// `Q_atoi` == C `atoi` on a token (leading int, 0 if none).
pub fn q_atoi(s: &str) -> i32 {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() && (b[i] as char).is_ascii_whitespace() {
        i += 1;
    }
    let start = i;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        i += 1;
    }
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    if start == i {
        return 0;
    }
    s[start..i].parse::<i64>().map(|v| v as i32).unwrap_or(0)
}
/// `Q_atof` == C `atof` on a token (longest leading float prefix; 0.0 if none).
pub fn q_atof(s: &str) -> f32 {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() && (b[i] as char).is_ascii_whitespace() {
        i += 1;
    }
    let start = i;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        i += 1;
    }
    let mut seen_digit = false;
    while i < b.len() && b[i].is_ascii_digit() {
        seen_digit = true;
        i += 1;
    }
    if i < b.len() && b[i] == b'.' {
        i += 1;
        while i < b.len() && b[i].is_ascii_digit() {
            seen_digit = true;
            i += 1;
        }
    }
    if !seen_digit {
        return 0.0;
    }
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        let mut j = i + 1;
        if j < b.len() && (b[j] == b'+' || b[j] == b'-') {
            j += 1;
        }
        let mut exp_digit = false;
        while j < b.len() && b[j].is_ascii_digit() {
            exp_digit = true;
            j += 1;
        }
        if exp_digit {
            i = j;
        }
    }
    s[start..i].parse::<f32>().unwrap_or(0.0)
}
/// `Q_stricmp` == ASCII case-insensitive compare.
pub fn q_stricmp(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).all(|(x, y)| x.eq_ignore_ascii_case(&y))
}

// ---------------------------------------------------------------------------
// #[repr(C)] mirror structs for offset/size computation (types from the
// original headers; integrator: dedup with the owning struct ports).
// Field names keep the C names on purpose.
// ---------------------------------------------------------------------------
/// `usercmd_t` (common/usercmd.h).
#[repr(C)]
#[allow(non_snake_case)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Usercmd {
    pub lerp_msec: i16,
    pub msec: u8,
    pub viewangles: vec3_t,
    pub forwardmove: f32,
    pub sidemove: f32,
    pub upmove: f32,
    pub lightlevel: u8,
    pub buttons: u16,
    pub impulse: u8,
    pub weaponselect: u8,
    pub impact_index: i32,
    pub impact_position: vec3_t,
}
pub type usercmd_t = Usercmd;

/// `event_args_t` (common/event_args.h).
#[repr(C)]
#[allow(non_snake_case)]
#[derive(Clone, Copy, Debug, Default)]
pub struct EventArgs {
    pub flags: i32,
    pub entindex: i32,
    pub origin: [f32; 3],
    pub angles: [f32; 3],
    pub velocity: [f32; 3],
    pub ducking: i32,
    pub fparam1: f32,
    pub fparam2: f32,
    pub iparam1: i32,
    pub iparam2: i32,
    pub bparam1: i32,
    pub bparam2: i32,
}
pub type event_args_t = EventArgs;

/// `movevars_t` (pm_shared/pm_movevars.h).
#[repr(C)]
#[allow(non_snake_case)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Movevars {
    pub gravity: f32,
    pub stopspeed: f32,
    pub maxspeed: f32,
    pub spectatormaxspeed: f32,
    pub accelerate: f32,
    pub airaccelerate: f32,
    pub wateraccelerate: f32,
    pub friction: f32,
    pub edgefriction: f32,
    pub waterfriction: f32,
    pub entgravity: f32,
    pub bounce: f32,
    pub stepsize: f32,
    pub maxvelocity: f32,
    pub zmax: f32,
    pub waveHeight: f32,
    pub footsteps: qboolean,
    pub skyName: [u8; 32],
    pub rollangle: f32,
    pub rollspeed: f32,
    pub skycolor_r: f32,
    pub skycolor_g: f32,
    pub skycolor_b: f32,
    pub skyvec_x: f32,
    pub skyvec_y: f32,
    pub skyvec_z: f32,
    pub features: i32,
    pub fog_settings: i32,
    pub wateralpha: f32,
    pub skydir_x: f32,
    pub skydir_y: f32,
    pub skydir_z: f32,
    pub skyangle: f32,
}
pub type movevars_t = Movevars;

/// `clientdata_t` (common/entity_state.h).
#[repr(C)]
#[allow(non_snake_case)]
#[derive(Clone, Copy, Debug)]
pub struct Clientdata {
    pub origin: vec3_t,
    pub velocity: vec3_t,
    pub viewmodel: i32,
    pub punchangle: vec3_t,
    pub flags: i32,
    pub waterlevel: i32,
    pub watertype: i32,
    pub view_ofs: vec3_t,
    pub health: f32,
    pub bInDuck: i32,
    pub weapons: i32,
    pub flTimeStepSound: i32,
    pub flDuckTime: i32,
    pub flSwimTime: i32,
    pub waterjumptime: i32,
    pub maxspeed: f32,
    pub fov: f32,
    pub weaponanim: i32,
    pub m_iId: i32,
    pub ammo_shells: i32,
    pub ammo_nails: i32,
    pub ammo_cells: i32,
    pub ammo_rockets: i32,
    pub m_flNextAttack: f32,
    pub tfstate: i32,
    pub pushmsec: i32,
    pub deadflag: i32,
    pub physinfo: [u8; MAX_PHYSINFO_STRING],
    pub iuser1: i32,
    pub iuser2: i32,
    pub iuser3: i32,
    pub iuser4: i32,
    pub fuser1: f32,
    pub fuser2: f32,
    pub fuser3: f32,
    pub fuser4: f32,
    pub vuser1: vec3_t,
    pub vuser2: vec3_t,
    pub vuser3: vec3_t,
    pub vuser4: vec3_t,
}
pub type clientdata_t = Clientdata;
impl Default for Clientdata {
    fn default() -> Self {
        Clientdata {
            origin: [0.0; 3], velocity: [0.0; 3], viewmodel: 0, punchangle: [0.0; 3],
            flags: 0, waterlevel: 0, watertype: 0, view_ofs: [0.0; 3], health: 0.0,
            bInDuck: 0, weapons: 0, flTimeStepSound: 0, flDuckTime: 0, flSwimTime: 0,
            waterjumptime: 0, maxspeed: 0.0, fov: 0.0, weaponanim: 0, m_iId: 0,
            ammo_shells: 0, ammo_nails: 0, ammo_cells: 0, ammo_rockets: 0,
            m_flNextAttack: 0.0, tfstate: 0, pushmsec: 0, deadflag: 0,
            physinfo: [0u8; MAX_PHYSINFO_STRING], iuser1: 0, iuser2: 0, iuser3: 0, iuser4: 0,
            fuser1: 0.0, fuser2: 0.0, fuser3: 0.0, fuser4: 0.0,
            vuser1: [0.0; 3], vuser2: [0.0; 3], vuser3: [0.0; 3], vuser4: [0.0; 3],
        }
    }
}

/// `weapon_data_t` (common/weaponinfo.h).
#[repr(C)]
#[allow(non_snake_case)]
#[derive(Clone, Copy, Debug, Default)]
pub struct WeaponData {
    pub m_iId: i32,
    pub m_iClip: i32,
    pub m_flNextPrimaryAttack: f32,
    pub m_flNextSecondaryAttack: f32,
    pub m_flTimeWeaponIdle: f32,
    pub m_fInReload: i32,
    pub m_fInSpecialReload: i32,
    pub m_flNextReload: f32,
    pub m_flPumpTime: f32,
    pub m_fReloadTime: f32,
    pub m_fAimedDamage: f32,
    pub m_fNextAimBonus: f32,
    pub m_fInZoom: i32,
    pub m_iWeaponState: i32,
    pub iuser1: i32,
    pub iuser2: i32,
    pub iuser3: i32,
    pub iuser4: i32,
    pub fuser1: f32,
    pub fuser2: f32,
    pub fuser3: f32,
    pub fuser4: f32,
}
pub type weapon_data_t = WeaponData;

/// `entity_state_t` (common/entity_state.h).
#[repr(C)]
#[allow(non_snake_case)]
#[derive(Clone, Copy, Debug, Default)]
pub struct EntityState {
    pub entityType: i32,
    pub number: i32,
    pub msg_time: f32,
    pub messagenum: i32,
    pub origin: vec3_t,
    pub angles: vec3_t,
    pub modelindex: i32,
    pub sequence: i32,
    pub frame: f32,
    pub colormap: i32,
    pub skin: i16,
    pub solid: i16,
    pub effects: i32,
    pub scale: f32,
    pub eflags: u8,
    pub rendermode: i32,
    pub renderamt: i32,
    pub rendercolor: Color24,
    pub renderfx: i32,
    pub movetype: i32,
    pub animtime: f32,
    pub framerate: f32,
    pub body: i32,
    pub controller: [u8; 4],
    pub blending: [u8; 4],
    pub velocity: vec3_t,
    pub mins: vec3_t,
    pub maxs: vec3_t,
    pub aiment: i32,
    pub owner: i32,
    pub friction: f32,
    pub gravity: f32,
    pub team: i32,
    pub playerclass: i32,
    pub health: i32,
    pub spectator: qboolean,
    pub weaponmodel: i32,
    pub gaitsequence: i32,
    pub basevelocity: vec3_t,
    pub usehull: i32,
    pub oldbuttons: i32,
    pub onground: i32,
    pub iStepLeft: i32,
    pub flFallVelocity: f32,
    pub fov: f32,
    pub weaponanim: i32,
    pub startpos: vec3_t,
    pub endpos: vec3_t,
    pub impacttime: f32,
    pub starttime: f32,
    pub iuser1: i32,
    pub iuser2: i32,
    pub iuser3: i32,
    pub iuser4: i32,
    pub fuser1: f32,
    pub fuser2: f32,
    pub fuser3: f32,
    pub fuser4: f32,
    pub vuser1: vec3_t,
    pub vuser2: vec3_t,
    pub vuser3: vec3_t,
    pub vuser4: vec3_t,
}
pub type entity_state_t = EntityState;

/// Byte offset of `entity_state_t.entityType` (used by the entity header codec).
pub const ENT_ENTITY_TYPE_OFFSET: usize = ::std::mem::offset_of!(EntityState, entityType);
/// Byte offset of `entity_state_t.number`.
pub const ENT_NUMBER_OFFSET: usize = ::std::mem::offset_of!(EntityState, number);

// ---------------------------------------------------------------------------
// delta_field_t / delta_t / delta_info_t (net_encode.h)
// ---------------------------------------------------------------------------
/// `delta_field_t` — static field description (name, offset, size).
#[derive(Clone, Copy, Debug)]
pub struct DeltaFieldInfo {
    pub name: &'static str,
    pub offset: i32,
    pub size: i32,
}
pub type delta_field_t = DeltaFieldInfo;

/// `delta_t` — one active delta field.
#[derive(Clone, Copy, Debug)]
pub struct DeltaField {
    pub name: &'static str,
    pub offset: i32,
    pub size: i32,
    pub flags: i32,
    pub multiplier: f32,
    pub post_multiplier: f32,
    pub bits: i32,
    pub bInactive: bool,
}
impl Default for DeltaField {
    fn default() -> Self {
        DeltaField {
            name: "",
            offset: 0,
            size: 0,
            flags: 0,
            multiplier: 0.0,
            post_multiplier: 0.0,
            bits: 0,
            bInactive: false,
        }
    }
}
pub type delta_t = DeltaField;

/// `pfnDeltaEncode`: custom encoder callback (game DLL). Receives the active
/// field list (mutable: set/unset `bInactive`) plus `from`/`to` struct bytes.
pub type DeltaEncodeFn = fn(&mut [DeltaField], &[u8], &[u8]);
pub type pfnDeltaEncode = DeltaEncodeFn;

/// `delta_info_t` — one delta table.
#[derive(Clone)]
pub struct DeltaInfo {
    pub pName: &'static str,
    pub pInfo: &'static [DeltaFieldInfo],
    pub maxFields: i32,
    pub pFields: Vec<DeltaField>,
    pub customEncode: i32,
    pub funcName: [u8; 32],
    pub userCallback: Option<DeltaEncodeFn>,
    pub bInitialized: bool,
}
impl DeltaInfo {
    pub fn numFields(&self) -> i32 {
        self.pFields.len() as i32
    }
    /// `funcName` as a string (up to first NUL).
    pub fn func_name_str(&self) -> String {
        let end = self.funcName.iter().position(|&c| c == 0).unwrap_or(32);
        String::from_utf8_lossy(&self.funcName[..end]).into_owned()
    }
    fn new(p_name: &'static str, p_info: &'static [DeltaFieldInfo]) -> Self {
        DeltaInfo {
            pName: p_name,
            pInfo: p_info,
            maxFields: p_info.len() as i32,
            pFields: Vec::new(),
            customEncode: CUSTOM_NONE,
            funcName: [0u8; 32],
            userCallback: None,
            bInitialized: false,
        }
    }
}
pub type delta_info_t = DeltaInfo;

// Field-info tables: name/offset/size exactly as the *_DEF lists in net_encode.c.
macro_rules! fi {
    ($name:literal, $off:expr, $size:expr) => {
        DeltaFieldInfo { name: $name, offset: ($off) as i32, size: $size }
    };
}

/// `cmd_fields` (usercmd_t, 16 entries).
pub static CMD_FIELDS: &[DeltaFieldInfo] = &[
    fi!("lerp_msec", ::std::mem::offset_of!(Usercmd, lerp_msec), 2),
    fi!("msec", ::std::mem::offset_of!(Usercmd, msec), 1),
    fi!("viewangles[0]", ::std::mem::offset_of!(Usercmd, viewangles), 4),
    fi!("viewangles[1]", ::std::mem::offset_of!(Usercmd, viewangles) + 4, 4),
    fi!("viewangles[2]", ::std::mem::offset_of!(Usercmd, viewangles) + 8, 4),
    fi!("forwardmove", ::std::mem::offset_of!(Usercmd, forwardmove), 4),
    fi!("sidemove", ::std::mem::offset_of!(Usercmd, sidemove), 4),
    fi!("upmove", ::std::mem::offset_of!(Usercmd, upmove), 4),
    fi!("lightlevel", ::std::mem::offset_of!(Usercmd, lightlevel), 1),
    fi!("buttons", ::std::mem::offset_of!(Usercmd, buttons), 2),
    fi!("impulse", ::std::mem::offset_of!(Usercmd, impulse), 1),
    fi!("weaponselect", ::std::mem::offset_of!(Usercmd, weaponselect), 1),
    fi!("impact_index", ::std::mem::offset_of!(Usercmd, impact_index), 4),
    fi!("impact_position[0]", ::std::mem::offset_of!(Usercmd, impact_position), 4),
    fi!("impact_position[1]", ::std::mem::offset_of!(Usercmd, impact_position) + 4, 4),
    fi!("impact_position[2]", ::std::mem::offset_of!(Usercmd, impact_position) + 8, 4),
];

/// `pm_fields` (movevars_t, 31 entries).
pub static PM_FIELDS: &[DeltaFieldInfo] = &[
    fi!("gravity", ::std::mem::offset_of!(Movevars, gravity), 4),
    fi!("stopspeed", ::std::mem::offset_of!(Movevars, stopspeed), 4),
    fi!("maxspeed", ::std::mem::offset_of!(Movevars, maxspeed), 4),
    fi!("spectatormaxspeed", ::std::mem::offset_of!(Movevars, spectatormaxspeed), 4),
    fi!("accelerate", ::std::mem::offset_of!(Movevars, accelerate), 4),
    fi!("airaccelerate", ::std::mem::offset_of!(Movevars, airaccelerate), 4),
    fi!("wateraccelerate", ::std::mem::offset_of!(Movevars, wateraccelerate), 4),
    fi!("friction", ::std::mem::offset_of!(Movevars, friction), 4),
    fi!("edgefriction", ::std::mem::offset_of!(Movevars, edgefriction), 4),
    fi!("waterfriction", ::std::mem::offset_of!(Movevars, waterfriction), 4),
    fi!("bounce", ::std::mem::offset_of!(Movevars, bounce), 4),
    fi!("stepsize", ::std::mem::offset_of!(Movevars, stepsize), 4),
    fi!("maxvelocity", ::std::mem::offset_of!(Movevars, maxvelocity), 4),
    fi!("zmax", ::std::mem::offset_of!(Movevars, zmax), 4),
    fi!("waveHeight", ::std::mem::offset_of!(Movevars, waveHeight), 4),
    fi!("footsteps", ::std::mem::offset_of!(Movevars, footsteps), 4),
    fi!("skyName", ::std::mem::offset_of!(Movevars, skyName), 32),
    fi!("rollangle", ::std::mem::offset_of!(Movevars, rollangle), 4),
    fi!("rollspeed", ::std::mem::offset_of!(Movevars, rollspeed), 4),
    fi!("skycolor_r", ::std::mem::offset_of!(Movevars, skycolor_r), 4),
    fi!("skycolor_g", ::std::mem::offset_of!(Movevars, skycolor_g), 4),
    fi!("skycolor_b", ::std::mem::offset_of!(Movevars, skycolor_b), 4),
    fi!("skyvec_x", ::std::mem::offset_of!(Movevars, skyvec_x), 4),
    fi!("skyvec_y", ::std::mem::offset_of!(Movevars, skyvec_y), 4),
    fi!("skyvec_z", ::std::mem::offset_of!(Movevars, skyvec_z), 4),
    fi!("fog_settings", ::std::mem::offset_of!(Movevars, fog_settings), 4),
    fi!("wateralpha", ::std::mem::offset_of!(Movevars, wateralpha), 4),
    fi!("skydir_x", ::std::mem::offset_of!(Movevars, skydir_x), 4),
    fi!("skydir_y", ::std::mem::offset_of!(Movevars, skydir_y), 4),
    fi!("skydir_z", ::std::mem::offset_of!(Movevars, skydir_z), 4),
    fi!("skyangle", ::std::mem::offset_of!(Movevars, skyangle), 4),
];

/// `ev_fields` (event_args_t, 18 entries).
pub static EV_FIELDS: &[DeltaFieldInfo] = &[
    fi!("flags", ::std::mem::offset_of!(EventArgs, flags), 4),
    fi!("entindex", ::std::mem::offset_of!(EventArgs, entindex), 4),
    fi!("origin[0]", ::std::mem::offset_of!(EventArgs, origin), 4),
    fi!("origin[1]", ::std::mem::offset_of!(EventArgs, origin) + 4, 4),
    fi!("origin[2]", ::std::mem::offset_of!(EventArgs, origin) + 8, 4),
    fi!("angles[0]", ::std::mem::offset_of!(EventArgs, angles), 4),
    fi!("angles[1]", ::std::mem::offset_of!(EventArgs, angles) + 4, 4),
    fi!("angles[2]", ::std::mem::offset_of!(EventArgs, angles) + 8, 4),
    fi!("velocity[0]", ::std::mem::offset_of!(EventArgs, velocity), 4),
    fi!("velocity[1]", ::std::mem::offset_of!(EventArgs, velocity) + 4, 4),
    fi!("velocity[2]", ::std::mem::offset_of!(EventArgs, velocity) + 8, 4),
    fi!("ducking", ::std::mem::offset_of!(EventArgs, ducking), 4),
    fi!("fparam1", ::std::mem::offset_of!(EventArgs, fparam1), 4),
    fi!("fparam2", ::std::mem::offset_of!(EventArgs, fparam2), 4),
    fi!("iparam1", ::std::mem::offset_of!(EventArgs, iparam1), 4),
    fi!("iparam2", ::std::mem::offset_of!(EventArgs, iparam2), 4),
    fi!("bparam1", ::std::mem::offset_of!(EventArgs, bparam1), 4),
    fi!("bparam2", ::std::mem::offset_of!(EventArgs, bparam2), 4),
];

/// `wd_fields` (weapon_data_t, 22 entries).
pub static WD_FIELDS: &[DeltaFieldInfo] = &[
    fi!("m_iId", ::std::mem::offset_of!(WeaponData, m_iId), 4),
    fi!("m_iClip", ::std::mem::offset_of!(WeaponData, m_iClip), 4),
    fi!("m_flNextPrimaryAttack", ::std::mem::offset_of!(WeaponData, m_flNextPrimaryAttack), 4),
    fi!("m_flNextSecondaryAttack", ::std::mem::offset_of!(WeaponData, m_flNextSecondaryAttack), 4),
    fi!("m_flTimeWeaponIdle", ::std::mem::offset_of!(WeaponData, m_flTimeWeaponIdle), 4),
    fi!("m_fInReload", ::std::mem::offset_of!(WeaponData, m_fInReload), 4),
    fi!("m_fInSpecialReload", ::std::mem::offset_of!(WeaponData, m_fInSpecialReload), 4),
    fi!("m_flNextReload", ::std::mem::offset_of!(WeaponData, m_flNextReload), 4),
    fi!("m_flPumpTime", ::std::mem::offset_of!(WeaponData, m_flPumpTime), 4),
    fi!("m_fReloadTime", ::std::mem::offset_of!(WeaponData, m_fReloadTime), 4),
    fi!("m_fAimedDamage", ::std::mem::offset_of!(WeaponData, m_fAimedDamage), 4),
    fi!("m_fNextAimBonus", ::std::mem::offset_of!(WeaponData, m_fNextAimBonus), 4),
    fi!("m_fInZoom", ::std::mem::offset_of!(WeaponData, m_fInZoom), 4),
    fi!("m_iWeaponState", ::std::mem::offset_of!(WeaponData, m_iWeaponState), 4),
    fi!("iuser1", ::std::mem::offset_of!(WeaponData, iuser1), 4),
    fi!("iuser2", ::std::mem::offset_of!(WeaponData, iuser2), 4),
    fi!("iuser3", ::std::mem::offset_of!(WeaponData, iuser3), 4),
    fi!("iuser4", ::std::mem::offset_of!(WeaponData, iuser4), 4),
    fi!("fuser1", ::std::mem::offset_of!(WeaponData, fuser1), 4),
    fi!("fuser2", ::std::mem::offset_of!(WeaponData, fuser2), 4),
    fi!("fuser3", ::std::mem::offset_of!(WeaponData, fuser3), 4),
    fi!("fuser4", ::std::mem::offset_of!(WeaponData, fuser4), 4),
];

/// `cd_fields` (clientdata_t, 56 entries).
pub static CD_FIELDS: &[DeltaFieldInfo] = &[
    fi!("origin[0]", ::std::mem::offset_of!(Clientdata, origin), 4),
    fi!("origin[1]", ::std::mem::offset_of!(Clientdata, origin) + 4, 4),
    fi!("origin[2]", ::std::mem::offset_of!(Clientdata, origin) + 8, 4),
    fi!("velocity[0]", ::std::mem::offset_of!(Clientdata, velocity), 4),
    fi!("velocity[1]", ::std::mem::offset_of!(Clientdata, velocity) + 4, 4),
    fi!("velocity[2]", ::std::mem::offset_of!(Clientdata, velocity) + 8, 4),
    fi!("viewmodel", ::std::mem::offset_of!(Clientdata, viewmodel), 4),
    fi!("punchangle[0]", ::std::mem::offset_of!(Clientdata, punchangle), 4),
    fi!("punchangle[1]", ::std::mem::offset_of!(Clientdata, punchangle) + 4, 4),
    fi!("punchangle[2]", ::std::mem::offset_of!(Clientdata, punchangle) + 8, 4),
    fi!("flags", ::std::mem::offset_of!(Clientdata, flags), 4),
    fi!("waterlevel", ::std::mem::offset_of!(Clientdata, waterlevel), 4),
    fi!("watertype", ::std::mem::offset_of!(Clientdata, watertype), 4),
    fi!("view_ofs[0]", ::std::mem::offset_of!(Clientdata, view_ofs), 4),
    fi!("view_ofs[1]", ::std::mem::offset_of!(Clientdata, view_ofs) + 4, 4),
    fi!("view_ofs[2]", ::std::mem::offset_of!(Clientdata, view_ofs) + 8, 4),
    fi!("health", ::std::mem::offset_of!(Clientdata, health), 4),
    fi!("bInDuck", ::std::mem::offset_of!(Clientdata, bInDuck), 4),
    fi!("weapons", ::std::mem::offset_of!(Clientdata, weapons), 4),
    fi!("flTimeStepSound", ::std::mem::offset_of!(Clientdata, flTimeStepSound), 4),
    fi!("flDuckTime", ::std::mem::offset_of!(Clientdata, flDuckTime), 4),
    fi!("flSwimTime", ::std::mem::offset_of!(Clientdata, flSwimTime), 4),
    fi!("waterjumptime", ::std::mem::offset_of!(Clientdata, waterjumptime), 4),
    fi!("maxspeed", ::std::mem::offset_of!(Clientdata, maxspeed), 4),
    fi!("fov", ::std::mem::offset_of!(Clientdata, fov), 4),
    fi!("weaponanim", ::std::mem::offset_of!(Clientdata, weaponanim), 4),
    fi!("m_iId", ::std::mem::offset_of!(Clientdata, m_iId), 4),
    fi!("ammo_shells", ::std::mem::offset_of!(Clientdata, ammo_shells), 4),
    fi!("ammo_nails", ::std::mem::offset_of!(Clientdata, ammo_nails), 4),
    fi!("ammo_cells", ::std::mem::offset_of!(Clientdata, ammo_cells), 4),
    fi!("ammo_rockets", ::std::mem::offset_of!(Clientdata, ammo_rockets), 4),
    fi!("m_flNextAttack", ::std::mem::offset_of!(Clientdata, m_flNextAttack), 4),
    fi!("tfstate", ::std::mem::offset_of!(Clientdata, tfstate), 4),
    fi!("pushmsec", ::std::mem::offset_of!(Clientdata, pushmsec), 4),
    fi!("deadflag", ::std::mem::offset_of!(Clientdata, deadflag), 4),
    fi!("physinfo", ::std::mem::offset_of!(Clientdata, physinfo), 256),
    fi!("iuser1", ::std::mem::offset_of!(Clientdata, iuser1), 4),
    fi!("iuser2", ::std::mem::offset_of!(Clientdata, iuser2), 4),
    fi!("iuser3", ::std::mem::offset_of!(Clientdata, iuser3), 4),
    fi!("iuser4", ::std::mem::offset_of!(Clientdata, iuser4), 4),
    fi!("fuser1", ::std::mem::offset_of!(Clientdata, fuser1), 4),
    fi!("fuser2", ::std::mem::offset_of!(Clientdata, fuser2), 4),
    fi!("fuser3", ::std::mem::offset_of!(Clientdata, fuser3), 4),
    fi!("fuser4", ::std::mem::offset_of!(Clientdata, fuser4), 4),
    fi!("vuser1[0]", ::std::mem::offset_of!(Clientdata, vuser1), 4),
    fi!("vuser1[1]", ::std::mem::offset_of!(Clientdata, vuser1) + 4, 4),
    fi!("vuser1[2]", ::std::mem::offset_of!(Clientdata, vuser1) + 8, 4),
    fi!("vuser2[0]", ::std::mem::offset_of!(Clientdata, vuser2), 4),
    fi!("vuser2[1]", ::std::mem::offset_of!(Clientdata, vuser2) + 4, 4),
    fi!("vuser2[2]", ::std::mem::offset_of!(Clientdata, vuser2) + 8, 4),
    fi!("vuser3[0]", ::std::mem::offset_of!(Clientdata, vuser3), 4),
    fi!("vuser3[1]", ::std::mem::offset_of!(Clientdata, vuser3) + 4, 4),
    fi!("vuser3[2]", ::std::mem::offset_of!(Clientdata, vuser3) + 8, 4),
    fi!("vuser4[0]", ::std::mem::offset_of!(Clientdata, vuser4), 4),
    fi!("vuser4[1]", ::std::mem::offset_of!(Clientdata, vuser4) + 4, 4),
    fi!("vuser4[2]", ::std::mem::offset_of!(Clientdata, vuser4) + 8, 4),
];

/// `ent_fields` (entity_state_t, 91 entries) — reused for player/custom tables in C.
pub static ENT_FIELDS: &[DeltaFieldInfo] = &[
    fi!("entityType", ::std::mem::offset_of!(EntityState, entityType), 4),
    fi!("origin[0]", ::std::mem::offset_of!(EntityState, origin), 4),
    fi!("origin[1]", ::std::mem::offset_of!(EntityState, origin) + 4, 4),
    fi!("origin[2]", ::std::mem::offset_of!(EntityState, origin) + 8, 4),
    fi!("angles[0]", ::std::mem::offset_of!(EntityState, angles), 4),
    fi!("angles[1]", ::std::mem::offset_of!(EntityState, angles) + 4, 4),
    fi!("angles[2]", ::std::mem::offset_of!(EntityState, angles) + 8, 4),
    fi!("modelindex", ::std::mem::offset_of!(EntityState, modelindex), 4),
    fi!("sequence", ::std::mem::offset_of!(EntityState, sequence), 4),
    fi!("frame", ::std::mem::offset_of!(EntityState, frame), 4),
    fi!("colormap", ::std::mem::offset_of!(EntityState, colormap), 4),
    fi!("skin", ::std::mem::offset_of!(EntityState, skin), 2),
    fi!("solid", ::std::mem::offset_of!(EntityState, solid), 2),
    fi!("effects", ::std::mem::offset_of!(EntityState, effects), 4),
    fi!("scale", ::std::mem::offset_of!(EntityState, scale), 4),
    fi!("eflags", ::std::mem::offset_of!(EntityState, eflags), 1),
    fi!("rendermode", ::std::mem::offset_of!(EntityState, rendermode), 4),
    fi!("renderamt", ::std::mem::offset_of!(EntityState, renderamt), 4),
    fi!("rendercolor.r", ::std::mem::offset_of!(EntityState, rendercolor) + ::std::mem::offset_of!(Color24, r), 1),
    fi!("rendercolor.g", ::std::mem::offset_of!(EntityState, rendercolor) + ::std::mem::offset_of!(Color24, g), 1),
    fi!("rendercolor.b", ::std::mem::offset_of!(EntityState, rendercolor) + ::std::mem::offset_of!(Color24, b), 1),
    fi!("renderfx", ::std::mem::offset_of!(EntityState, renderfx), 4),
    fi!("movetype", ::std::mem::offset_of!(EntityState, movetype), 4),
    fi!("animtime", ::std::mem::offset_of!(EntityState, animtime), 4),
    fi!("framerate", ::std::mem::offset_of!(EntityState, framerate), 4),
    fi!("body", ::std::mem::offset_of!(EntityState, body), 4),
    fi!("controller[0]", ::std::mem::offset_of!(EntityState, controller), 1),
    fi!("controller[1]", ::std::mem::offset_of!(EntityState, controller) + 1, 1),
    fi!("controller[2]", ::std::mem::offset_of!(EntityState, controller) + 2, 1),
    fi!("controller[3]", ::std::mem::offset_of!(EntityState, controller) + 3, 1),
    fi!("blending[0]", ::std::mem::offset_of!(EntityState, blending), 1),
    fi!("blending[1]", ::std::mem::offset_of!(EntityState, blending) + 1, 1),
    fi!("blending[2]", ::std::mem::offset_of!(EntityState, blending) + 2, 1),
    fi!("blending[3]", ::std::mem::offset_of!(EntityState, blending) + 3, 1),
    fi!("velocity[0]", ::std::mem::offset_of!(EntityState, velocity), 4),
    fi!("velocity[1]", ::std::mem::offset_of!(EntityState, velocity) + 4, 4),
    fi!("velocity[2]", ::std::mem::offset_of!(EntityState, velocity) + 8, 4),
    fi!("mins[0]", ::std::mem::offset_of!(EntityState, mins), 4),
    fi!("mins[1]", ::std::mem::offset_of!(EntityState, mins) + 4, 4),
    fi!("mins[2]", ::std::mem::offset_of!(EntityState, mins) + 8, 4),
    fi!("maxs[0]", ::std::mem::offset_of!(EntityState, maxs), 4),
    fi!("maxs[1]", ::std::mem::offset_of!(EntityState, maxs) + 4, 4),
    fi!("maxs[2]", ::std::mem::offset_of!(EntityState, maxs) + 8, 4),
    fi!("aiment", ::std::mem::offset_of!(EntityState, aiment), 4),
    fi!("owner", ::std::mem::offset_of!(EntityState, owner), 4),
    fi!("friction", ::std::mem::offset_of!(EntityState, friction), 4),
    fi!("gravity", ::std::mem::offset_of!(EntityState, gravity), 4),
    fi!("team", ::std::mem::offset_of!(EntityState, team), 4),
    fi!("playerclass", ::std::mem::offset_of!(EntityState, playerclass), 4),
    fi!("health", ::std::mem::offset_of!(EntityState, health), 4),
    fi!("spectator", ::std::mem::offset_of!(EntityState, spectator), 4),
    fi!("weaponmodel", ::std::mem::offset_of!(EntityState, weaponmodel), 4),
    fi!("gaitsequence", ::std::mem::offset_of!(EntityState, gaitsequence), 4),
    fi!("basevelocity[0]", ::std::mem::offset_of!(EntityState, basevelocity), 4),
    fi!("basevelocity[1]", ::std::mem::offset_of!(EntityState, basevelocity) + 4, 4),
    fi!("basevelocity[2]", ::std::mem::offset_of!(EntityState, basevelocity) + 8, 4),
    fi!("usehull", ::std::mem::offset_of!(EntityState, usehull), 4),
    fi!("oldbuttons", ::std::mem::offset_of!(EntityState, oldbuttons), 4),
    fi!("onground", ::std::mem::offset_of!(EntityState, onground), 4),
    fi!("iStepLeft", ::std::mem::offset_of!(EntityState, iStepLeft), 4),
    fi!("flFallVelocity", ::std::mem::offset_of!(EntityState, flFallVelocity), 4),
    fi!("fov", ::std::mem::offset_of!(EntityState, fov), 4),
    fi!("weaponanim", ::std::mem::offset_of!(EntityState, weaponanim), 4),
    fi!("startpos[0]", ::std::mem::offset_of!(EntityState, startpos), 4),
    fi!("startpos[1]", ::std::mem::offset_of!(EntityState, startpos) + 4, 4),
    fi!("startpos[2]", ::std::mem::offset_of!(EntityState, startpos) + 8, 4),
    fi!("endpos[0]", ::std::mem::offset_of!(EntityState, endpos), 4),
    fi!("endpos[1]", ::std::mem::offset_of!(EntityState, endpos) + 4, 4),
    fi!("endpos[2]", ::std::mem::offset_of!(EntityState, endpos) + 8, 4),
    fi!("impacttime", ::std::mem::offset_of!(EntityState, impacttime), 4),
    fi!("starttime", ::std::mem::offset_of!(EntityState, starttime), 4),
    fi!("iuser1", ::std::mem::offset_of!(EntityState, iuser1), 4),
    fi!("iuser2", ::std::mem::offset_of!(EntityState, iuser2), 4),
    fi!("iuser3", ::std::mem::offset_of!(EntityState, iuser3), 4),
    fi!("iuser4", ::std::mem::offset_of!(EntityState, iuser4), 4),
    fi!("fuser1", ::std::mem::offset_of!(EntityState, fuser1), 4),
    fi!("fuser2", ::std::mem::offset_of!(EntityState, fuser2), 4),
    fi!("fuser3", ::std::mem::offset_of!(EntityState, fuser3), 4),
    fi!("fuser4", ::std::mem::offset_of!(EntityState, fuser4), 4),
    fi!("vuser1[0]", ::std::mem::offset_of!(EntityState, vuser1), 4),
    fi!("vuser1[1]", ::std::mem::offset_of!(EntityState, vuser1) + 4, 4),
    fi!("vuser1[2]", ::std::mem::offset_of!(EntityState, vuser1) + 8, 4),
    fi!("vuser2[0]", ::std::mem::offset_of!(EntityState, vuser2), 4),
    fi!("vuser2[1]", ::std::mem::offset_of!(EntityState, vuser2) + 4, 4),
    fi!("vuser2[2]", ::std::mem::offset_of!(EntityState, vuser2) + 8, 4),
    fi!("vuser3[0]", ::std::mem::offset_of!(EntityState, vuser3), 4),
    fi!("vuser3[1]", ::std::mem::offset_of!(EntityState, vuser3) + 4, 4),
    fi!("vuser3[2]", ::std::mem::offset_of!(EntityState, vuser3) + 8, 4),
    fi!("vuser4[0]", ::std::mem::offset_of!(EntityState, vuser4), 4),
    fi!("vuser4[1]", ::std::mem::offset_of!(EntityState, vuser4) + 4, 4),
    fi!("vuser4[2]", ::std::mem::offset_of!(EntityState, vuser4) + 8, 4),
];

// ---------------------------------------------------------------------------
// COM_ParseFile port (common.c) — tokeniser for delta.lst.
// ---------------------------------------------------------------------------
/// Byte-cursor tokeniser mirroring `COM_ParseFile`: skips whitespace (<= ' ')
/// and `//` comments, quoted strings, single-char tokens `{ } ( ) ' ,`,
/// regular words stop at whitespace or those delimiters. A NUL byte is EOF.
pub struct ScriptParser<'a> {
    pub data: &'a [u8],
    pub pos: usize,
}
impl<'a> ScriptParser<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        ScriptParser { data, pos: 0 }
    }
    fn is_single(c: u8) -> bool {
        matches!(c, b'{' | b'}' | b')' | b'(' | b'\'' | b',')
    }
    /// `COM_ParseFile` — next token, or `None` at EOF.
    pub fn COM_ParseFile(&mut self) -> Option<String> {
        // skip whitespace / comments
        loop {
            if self.pos >= self.data.len() {
                return None;
            }
            let c = self.data[self.pos];
            if c == 0 {
                return None;
            }
            if c <= b' ' {
                self.pos += 1;
                continue;
            }
            if c == b'/' && self.pos + 1 < self.data.len() && self.data[self.pos + 1] == b'/' {
                while self.pos < self.data.len() && self.data[self.pos] != b'\n' && self.data[self.pos] != 0 {
                    self.pos += 1;
                }
                continue;
            }
            break;
        }
        let c = self.data[self.pos];
        // quoted string
        if c == b'"' {
            self.pos += 1;
            let mut tok: Vec<u8> = Vec::new();
            loop {
                if self.pos >= self.data.len() {
                    break;
                }
                let ch = self.data[self.pos];
                self.pos += 1;
                if ch == 0 {
                    break;
                }
                if ch == b'\\' && self.pos < self.data.len() && self.data[self.pos] == b'"' {
                    tok.push(b'"');
                    self.pos += 1;
                    continue;
                }
                if ch == b'"' {
                    break;
                }
                tok.push(ch);
            }
            return Some(String::from_utf8_lossy(&tok).into_owned());
        }
        // single-char tokens
        if Self::is_single(c) {
            self.pos += 1;
            return Some((c as char).to_string());
        }
        // regular word
        let mut tok: Vec<u8> = Vec::new();
        while self.pos < self.data.len() {
            let ch = self.data[self.pos];
            if ch <= b' ' || Self::is_single(ch) {
                break;
            }
            tok.push(ch);
            self.pos += 1;
        }
        Some(String::from_utf8_lossy(&tok).into_owned())
    }
}

// ---------------------------------------------------------------------------
// Byte-slice field access helpers (C pointer arithmetic, bounds-guarded:
// out-of-range bytes read as 0 / writes are dropped instead of UB).
// ---------------------------------------------------------------------------
fn rd_u8(b: &[u8], off: i32) -> u8 {
    if off < 0 { 0 } else { b.get(off as usize).copied().unwrap_or(0) }
}
fn rd_i8(b: &[u8], off: i32) -> i8 {
    rd_u8(b, off) as i8
}
fn rd_u16(b: &[u8], off: i32) -> u16 {
    let lo = rd_u8(b, off) as u16;
    let hi = rd_u8(b, off + 1) as u16;
    lo | (hi << 8)
}
fn rd_i16(b: &[u8], off: i32) -> i16 {
    rd_u16(b, off) as i16
}
fn rd_u32(b: &[u8], off: i32) -> u32 {
    let mut v: u32 = 0;
    for i in 0..4 {
        v |= (rd_u8(b, off + i) as u32) << (8 * i);
    }
    v
}
fn rd_i32(b: &[u8], off: i32) -> i32 {
    rd_u32(b, off) as i32
}
fn rd_f32(b: &[u8], off: i32) -> f32 {
    f32::from_bits(rd_u32(b, off))
}
fn wr_u8(b: &mut [u8], off: i32, v: u8) {
    if off >= 0 {
        if let Some(slot) = b.get_mut(off as usize) {
            *slot = v;
        }
    }
}
fn wr_u16(b: &mut [u8], off: i32, v: u16) {
    wr_u8(b, off, v as u8);
    wr_u8(b, off + 1, (v >> 8) as u8);
}
fn wr_u32(b: &mut [u8], off: i32, v: u32) {
    for i in 0..4 {
        wr_u8(b, off + i, (v >> (8 * i)) as u8);
    }
}
fn wr_f32(b: &mut [u8], off: i32, v: f32) {
    wr_u32(b, off, v.to_bits());
}
/// NUL-terminated bytes at `off` (C string view into the struct).
fn cstr(b: &[u8], off: i32) -> Vec<u8> {
    if off < 0 {
        return Vec::new();
    }
    let start = off as usize;
    if start >= b.len() {
        return Vec::new();
    }
    let mut end = start;
    while end < b.len() && b[end] != 0 {
        end += 1;
    }
    b[start..end].to_vec()
}
/// `Q_strncpy(dst, src, size)`: copy up to `size-1` chars, always NUL-terminate,
/// never pad past the NUL.
fn q_strncpy(dst: &mut [u8], src: &[u8], size: i32) {
    if size <= 0 || dst.is_empty() {
        return;
    }
    let n = core::cmp::min(src.len(), (size - 1) as usize);
    let n = core::cmp::min(n, dst.len().saturating_sub(1).max(0));
    dst[..n].copy_from_slice(&src[..n]);
    if n < dst.len() {
        dst[n] = 0;
    }
}

// ---------------------------------------------------------------------------
// Delta_ClampIntegerField (exact C table, bits 1..=16; other bits unchanged)
// ---------------------------------------------------------------------------
pub fn Delta_ClampIntegerField(i_value: i32, b_signed: bool, bits: i32) -> i32 {
    match bits {
        1 => bound(0, (i_value as u8) as i32, 1),
        2..=16 => {
            if b_signed {
                // C: bound(-(1<<(bits-1)), (short)iValue, (1<<(bits-1))-1)
                let lo = -(1i32 << (bits - 1));
                let hi = (1i32 << (bits - 1)) - 1;
                bound(lo, (i_value as i16) as i32, hi)
            } else {
                // C: boundmax((word)iValue, (1<<bits)-1)
                boundmax((i_value as u16) as i32, (1i32 << bits) - 1)
            }
        }
        _ => i_value,
    }
}

// ---------------------------------------------------------------------------
// Delta_CompareField / Delta_WriteField / Delta_ReadField (byte slices)
// ---------------------------------------------------------------------------
/// `Delta_CompareField`: true == equal (unchanged). Faithful quirks kept:
/// FLOAT/ANGLE compare raw float bits; TIMEWINDOW_* compare the *bit pattern*
/// of the rounded float difference; inactive fields always compare equal.
pub fn Delta_CompareField(p_field: &DeltaField, from: &[u8], to: &[u8], timebase: f32) -> bool {
    let b_signed = p_field.flags & DT_SIGNED != 0;
    let off = p_field.offset;
    if p_field.bInactive {
        return true;
    }
    let mut from_f: i32 = 0;
    let mut to_f: i32 = 0;
    if p_field.flags & DT_BYTE != 0 {
        if b_signed {
            from_f = rd_i8(from, off) as i32;
            to_f = rd_i8(to, off) as i32;
        } else {
            from_f = rd_u8(from, off) as i32;
            to_f = rd_u8(to, off) as i32;
        }
        from_f = Delta_ClampIntegerField(from_f, b_signed, p_field.bits);
        to_f = Delta_ClampIntegerField(to_f, b_signed, p_field.bits);
        if p_field.multiplier != 1.0f32 {
            from_f = (from_f as f32 * p_field.multiplier) as i32;
            to_f = (to_f as f32 * p_field.multiplier) as i32;
        }
    } else if p_field.flags & DT_SHORT != 0 {
        if b_signed {
            from_f = rd_i16(from, off) as i32;
            to_f = rd_i16(to, off) as i32;
        } else {
            from_f = rd_u16(from, off) as i32;
            to_f = rd_u16(to, off) as i32;
        }
        from_f = Delta_ClampIntegerField(from_f, b_signed, p_field.bits);
        to_f = Delta_ClampIntegerField(to_f, b_signed, p_field.bits);
        if p_field.multiplier != 1.0f32 {
            from_f = (from_f as f32 * p_field.multiplier) as i32;
            to_f = (to_f as f32 * p_field.multiplier) as i32;
        }
    } else if p_field.flags & DT_INTEGER != 0 {
        if b_signed {
            from_f = rd_i32(from, off);
            to_f = rd_i32(to, off);
        } else {
            from_f = rd_u32(from, off) as i32;
            to_f = rd_u32(to, off) as i32;
        }
        from_f = Delta_ClampIntegerField(from_f, b_signed, p_field.bits);
        to_f = Delta_ClampIntegerField(to_f, b_signed, p_field.bits);
        if p_field.multiplier != 1.0f32 {
            from_f = (from_f as f32 * p_field.multiplier) as i32;
            to_f = (to_f as f32 * p_field.multiplier) as i32;
        }
    } else if p_field.flags & (DT_FLOAT | DT_ANGLE) != 0 {
        from_f = rd_i32(from, off);
        to_f = rd_i32(to, off);
    } else if p_field.flags & DT_TIMEWINDOW_8 != 0 {
        let mut val_a = q_rint(rd_f32(from, off) * 100.0f32) as f32;
        let mut val_b = q_rint(rd_f32(to, off) * 100.0f32) as f32;
        val_a -= q_rint(timebase * 100.0f32) as f32;
        val_b -= q_rint(timebase * 100.0f32) as f32;
        from_f = val_a.to_bits() as i32;
        to_f = val_b.to_bits() as i32;
    } else if p_field.flags & DT_TIMEWINDOW_BIG != 0 {
        let mut val_a = rd_f32(from, off);
        let mut val_b = rd_f32(to, off);
        if p_field.multiplier != 1.0f32 {
            val_a *= p_field.multiplier;
            val_b *= p_field.multiplier;
            val_a = (timebase * p_field.multiplier) - val_a;
            val_b = (timebase * p_field.multiplier) - val_b;
        } else {
            val_a = timebase - val_a;
            val_b = timebase - val_b;
        }
        from_f = val_a.to_bits() as i32;
        to_f = val_b.to_bits() as i32;
    } else if p_field.flags & DT_STRING != 0 {
        to_f = if cstr(from, off) == cstr(to, off) { 0 } else { 1 };
    }
    from_f == to_f
}

/// `Delta_WriteField`: writes the changed bit (+ value if changed). Returns changed.
pub fn Delta_WriteField(
    msg: &mut Sizebuf,
    p_field: &DeltaField,
    from: &[u8],
    to: &[u8],
    timebase: f32,
) -> bool {
    let b_signed = p_field.flags & DT_SIGNED != 0;
    let off = p_field.offset;
    if Delta_CompareField(p_field, from, to, timebase) {
        msg.BF_WriteOneBit(0);
        return false;
    }
    msg.BF_WriteOneBit(1);
    if p_field.flags & DT_BYTE != 0 {
        let mut i_value = rd_u8(to, off) as u32;
        i_value = Delta_ClampIntegerField(i_value as i32, b_signed, p_field.bits) as u32;
        if p_field.multiplier != 1.0f32 {
            i_value = (i_value as f32 * p_field.multiplier) as u32;
        }
        msg.BF_WriteBitLong(i_value, p_field.bits, b_signed);
    } else if p_field.flags & DT_SHORT != 0 {
        let mut i_value = rd_u16(to, off) as u32;
        i_value = Delta_ClampIntegerField(i_value as i32, b_signed, p_field.bits) as u32;
        if p_field.multiplier != 1.0f32 {
            i_value = (i_value as f32 * p_field.multiplier) as u32;
        }
        msg.BF_WriteBitLong(i_value, p_field.bits, b_signed);
    } else if p_field.flags & DT_INTEGER != 0 {
        let mut i_value = rd_u32(to, off);
        i_value = Delta_ClampIntegerField(i_value as i32, b_signed, p_field.bits) as u32;
        if p_field.multiplier != 1.0f32 {
            i_value = (i_value as f32 * p_field.multiplier) as u32;
        }
        msg.BF_WriteBitLong(i_value, p_field.bits, b_signed);
    } else if p_field.flags & DT_FLOAT != 0 {
        let fl_value = rd_f32(to, off);
        let i_value = (fl_value * p_field.multiplier) as i32;
        msg.BF_WriteBitLong(i_value as u32, p_field.bits, b_signed);
    } else if p_field.flags & DT_ANGLE != 0 {
        let fl_angle = rd_f32(to, off);
        // NOTE (C): multipliers are never applied to angles.
        msg.BF_WriteBitAngle(fl_angle, p_field.bits);
    } else if p_field.flags & DT_TIMEWINDOW_8 != 0 {
        let fl_value = rd_f32(to, off);
        let fl_time = (q_rint(timebase * 100.0f32) - q_rint(fl_value * 100.0f32)) as f32;
        let i_value = fl_time.abs() as u32;
        msg.BF_WriteBitLong(i_value, p_field.bits, b_signed);
    } else if p_field.flags & DT_TIMEWINDOW_BIG != 0 {
        let fl_value = rd_f32(to, off);
        let fl_time = (timebase * p_field.multiplier) - (fl_value * p_field.multiplier);
        let i_value = fl_time.abs() as u32;
        msg.BF_WriteBitLong(i_value, p_field.bits, b_signed);
    } else if p_field.flags & DT_STRING != 0 {
        let s = cstr(to, off);
        msg.BF_WriteString(Some(&s));
    }
    true
}

/// `Delta_ReadField`: reads the changed bit (+ value), reconstructs into `to`.
/// `to` must already hold a copy of `from` (callers do `*to = *from` first, as in C).
/// Returns the changed flag.
pub fn Delta_ReadField(
    msg: &mut Sizebuf,
    p_field: &DeltaField,
    from: &[u8],
    to: &mut [u8],
    timebase: f32,
) -> bool {
    let b_signed = p_field.flags & DT_SIGNED != 0;
    let off = p_field.offset;
    let b_changed = msg.BF_ReadOneBit() != 0;
    assert!(p_field.multiplier != 0.0f32, "Delta_ReadField: multiplier != 0");
    if p_field.flags & DT_BYTE != 0 {
        let i_value: u32;
        if b_changed {
            let mut v = msg.BF_ReadBitLong(p_field.bits, b_signed);
            if p_field.multiplier != 1.0f32 {
                v = (v as f32 / p_field.multiplier) as u32;
            }
            i_value = v;
        } else {
            i_value = rd_u8(from, off) as u32;
        }
        wr_u8(to, off, i_value as u8);
    } else if p_field.flags & DT_SHORT != 0 {
        let i_value: u32;
        if b_changed {
            let mut v = msg.BF_ReadBitLong(p_field.bits, b_signed);
            if p_field.multiplier != 1.0f32 {
                v = (v as f32 / p_field.multiplier) as u32;
            }
            i_value = v;
        } else {
            i_value = rd_u16(from, off) as u32;
        }
        wr_u16(to, off, i_value as u16);
    } else if p_field.flags & DT_INTEGER != 0 {
        let i_value: u32;
        if b_changed {
            let mut v = msg.BF_ReadBitLong(p_field.bits, b_signed);
            if p_field.multiplier != 1.0f32 {
                v = (v as f32 / p_field.multiplier) as u32;
            }
            i_value = v;
        } else {
            i_value = rd_u32(from, off);
        }
        wr_u32(to, off, i_value);
    } else if p_field.flags & DT_FLOAT != 0 {
        let fl_value: f32;
        if b_changed {
            let i_value = msg.BF_ReadBitLong(p_field.bits, b_signed);
            let mut v = (i_value as i32) as f32 * (1.0f32 / p_field.multiplier);
            v *= p_field.post_multiplier;
            fl_value = v;
        } else {
            fl_value = rd_f32(from, off);
        }
        wr_f32(to, off, fl_value);
    } else if p_field.flags & DT_ANGLE != 0 {
        let fl_angle: f32;
        if b_changed {
            fl_angle = msg.BF_ReadBitAngle(p_field.bits);
        } else {
            fl_angle = rd_f32(from, off);
        }
        wr_f32(to, off, fl_angle);
    } else if p_field.flags & DT_TIMEWINDOW_8 != 0 {
        let fl_time: f32;
        if b_changed {
            let i_value = msg.BF_ReadBitLong(p_field.bits, b_signed);
            // C quirk kept: (int)(iValue * 0.01f) truncates in float, sign lost on write.
            let fl_value = ((i_value as f32 * 0.01f32) as i32) as f32;
            fl_time = timebase + fl_value;
        } else {
            fl_time = rd_f32(from, off);
        }
        wr_f32(to, off, fl_time);
    } else if p_field.flags & DT_TIMEWINDOW_BIG != 0 {
        let fl_time: f32;
        if b_changed {
            let i_value = msg.BF_ReadBitLong(p_field.bits, b_signed);
            let fl_value = (i_value as i32) as f32 * (1.0f32 / p_field.multiplier);
            fl_time = timebase + fl_value;
        } else {
            fl_time = rd_f32(from, off);
        }
        wr_f32(to, off, fl_time);
    } else if p_field.flags & DT_STRING != 0 {
        let p_str: Vec<u8>;
        if b_changed {
            p_str = msg.BF_ReadString();
        } else {
            p_str = cstr(from, off);
        }
        if p_field.size > 0 && off >= 0 {
            let start = off as usize;
            if start < to.len() {
                let avail = core::cmp::min(p_field.size as usize, to.len() - start);
                // Q_strncpy(pOut, pStr, pField->size), bounded by the real slice:
                let mut tmp = vec![0u8; avail];
                q_strncpy(&mut tmp, &p_str, p_field.size);
                to[start..start + avail].copy_from_slice(&tmp);
            }
        }
    }
    b_changed
}

// ---------------------------------------------------------------------------
// Field-list helpers (C takes a `delta_t*`; Rust takes the slice of a table).
// ---------------------------------------------------------------------------
/// `Delta_FindField` — index of `fieldname` in `fields`, or -1.
/// (C additionally verifies the list belongs to a known table via pointer
/// identity; a Rust slice taken from a table is valid by construction.)
pub fn Delta_FindField(fields: &[DeltaField], fieldname: &str) -> i32 {
    if fieldname.is_empty() {
        return -1;
    }
    for (i, f) in fields.iter().enumerate() {
        if f.name == fieldname {
            return i as i32;
        }
    }
    -1
}
/// `Delta_SetField`: mark field active.
pub fn Delta_SetField(fields: &mut [DeltaField], fieldname: &str) {
    for f in fields.iter_mut() {
        if f.name == fieldname {
            f.bInactive = false;
            return;
        }
    }
}
/// `Delta_UnsetField`: mark field inactive (never transmitted, always "equal").
pub fn Delta_UnsetField(fields: &mut [DeltaField], fieldname: &str) {
    for f in fields.iter_mut() {
        if f.name == fieldname {
            f.bInactive = true;
            return;
        }
    }
}
/// `Delta_SetFieldByIndex`.
pub fn Delta_SetFieldByIndex(fields: &mut [DeltaField], field_number: i32) {
    if field_number >= 0 && (field_number as usize) < fields.len() {
        fields[field_number as usize].bInactive = false;
    }
}
/// `Delta_UnsetFieldByIndex`.
pub fn Delta_UnsetFieldByIndex(fields: &mut [DeltaField], field_number: i32) {
    if field_number >= 0 && (field_number as usize) < fields.len() {
        fields[field_number as usize].bInactive = true;
    }
}
/// `Delta_FindFieldInfo` (exact `Q_strcmp` match).
pub fn Delta_FindFieldInfo<'a>(p_info: &'a [DeltaFieldInfo], field_name: &str) -> Option<&'a DeltaFieldInfo> {
    if field_name.is_empty() {
        return None;
    }
    p_info.iter().find(|f| f.name == field_name)
}
/// `Delta_IndexForFieldInfo`: index or -1.
pub fn Delta_IndexForFieldInfo(p_info: &[DeltaFieldInfo], field_name: &str) -> i32 {
    if field_name.is_empty() {
        return -1;
    }
    for (i, f) in p_info.iter().enumerate() {
        if f.name == field_name {
            return i as i32;
        }
    }
    -1
}

// ---------------------------------------------------------------------------
// DeltaState — the C globals `dt_info[]` + `delta_init`, encapsulated.
// ---------------------------------------------------------------------------
pub struct DeltaState {
    pub tables: Vec<DeltaInfo>,
    pub delta_init: bool,
}
impl Default for DeltaState {
    fn default() -> Self {
        Self::new()
    }
}
impl DeltaState {
    pub fn new() -> Self {
        DeltaState {
            tables: vec![
                DeltaInfo::new("event_t", EV_FIELDS),
                DeltaInfo::new("movevars_t", PM_FIELDS),
                DeltaInfo::new("usercmd_t", CMD_FIELDS),
                DeltaInfo::new("clientdata_t", CD_FIELDS),
                DeltaInfo::new("weapon_data_t", WD_FIELDS),
                DeltaInfo::new("entity_state_t", ENT_FIELDS),
                DeltaInfo::new("entity_state_player_t", ENT_FIELDS),
                DeltaInfo::new("custom_entity_state_t", ENT_FIELDS),
            ],
            delta_init: false,
        }
    }

    /// `Delta_NumTables`.
    pub fn Delta_NumTables(&self) -> i32 {
        self.tables.len() as i32
    }
    /// `Delta_FindStruct` — case-insensitive (`Q_stricmp`); index of the table.
    pub fn Delta_FindStruct(&self, name: &str) -> Option<usize> {
        if name.is_empty() {
            return None;
        }
        self.tables.iter().position(|t| q_stricmp(t.pName, name))
    }
    /// `Delta_FindStructByIndex`.
    pub fn Delta_FindStructByIndex(&self, index: i32) -> Option<usize> {
        if index < 0 || index as usize >= self.tables.len() {
            None
        } else {
            Some(index as usize)
        }
    }
    /// `Delta_FindStructByEncoder` — by `funcName`.
    pub fn Delta_FindStructByEncoder(&self, encoder_name: &str) -> Option<usize> {
        if encoder_name.is_empty() {
            return None;
        }
        self.tables.iter().position(|t| q_stricmp(&t.func_name_str(), encoder_name))
    }
    /// `Delta_FindStructByDelta` — the table owning this exact field slice.
    pub fn Delta_FindStructByDelta(&self, p_fields: &[DeltaField]) -> Option<usize> {
        if p_fields.is_empty() {
            return None;
        }
        let ptr = p_fields.as_ptr();
        self.tables.iter().position(|t| !t.pFields.is_empty() && t.pFields.as_ptr() == ptr)
    }

    /// `Delta_CustomEncode`: activate all fields, then call the user callback.
    pub fn Delta_CustomEncode(&mut self, table: usize, from: &[u8], to: &[u8]) {
        for f in self.tables[table].pFields.iter_mut() {
            f.bInactive = false;
        }
        if let Some(cb) = self.tables[table].userCallback {
            cb(&mut self.tables[table].pFields, from, to);
        }
    }

    /// `Delta_AddField`.
    pub fn Delta_AddField(
        &mut self,
        p_struct_name: &str,
        p_name: &str,
        flags: i32,
        bits: i32,
        mul: f32,
        post_mul: f32,
    ) -> bool {
        let dt_idx = match self.Delta_FindStruct(p_struct_name) {
            Some(i) => i,
            None => return false,
        };
        if self.tables[dt_idx].pFields.iter().any(|f| f.name == p_name) {
            return false;
        }
        let info = match Delta_FindFieldInfo(self.tables[dt_idx].pInfo, p_name) {
            Some(i) => *i,
            None => return false,
        };
        if self.tables[dt_idx].numFields() + 1 > self.tables[dt_idx].maxFields {
            return false;
        }
        self.tables[dt_idx].pFields.push(DeltaField {
            name: info.name,
            offset: info.offset,
            size: info.size,
            flags,
            multiplier: mul,
            post_multiplier: post_mul,
            bits,
            bInactive: false,
        });
        true
    }

    /// `Delta_WriteTableField` (svc_deltatable). panics like C `ASSERT` when the
    /// table is missing/uninitialized or the field name is unknown.
    pub fn Delta_WriteTableField(&self, msg: &mut Sizebuf, table_index: i32, p_field: &DeltaField) {
        assert!(p_field.name != "", "Delta_WriteTableField: field not initialized");
        let dt_idx = self
            .Delta_FindStructByIndex(table_index)
            .expect("Delta_WriteTableField: bad tableIndex");
        let dt = &self.tables[dt_idx];
        assert!(dt.bInitialized, "Delta_WriteTableField: table not initialized");
        let name_index = Delta_IndexForFieldInfo(dt.pInfo, p_field.name);
        assert!(
            name_index >= 0 && name_index < dt.maxFields,
            "Delta_WriteTableField: bad nameIndex"
        );
        msg.BF_WriteByte(svc_deltatable as i32);
        msg.BF_WriteUBitLong(table_index as u32, 4);
        msg.BF_WriteUBitLong(name_index as u32, 8);
        msg.BF_WriteUBitLong(p_field.flags as u32, 10);
        msg.BF_WriteUBitLong((p_field.bits - 1) as u32, 5);
        if p_field.multiplier != 1.0f32 {
            msg.BF_WriteOneBit(1);
            msg.BF_WriteFloat(p_field.multiplier);
        } else {
            msg.BF_WriteOneBit(0);
        }
        if p_field.post_multiplier != 1.0f32 {
            msg.BF_WriteOneBit(1);
            msg.BF_WriteFloat(p_field.post_multiplier);
        } else {
            msg.BF_WriteOneBit(0);
        }
    }

    /// `Delta_ParseTableField`. The leading `svc_deltatable` byte is consumed by
    /// the dispatcher in C (cl_parse) before this call — same here: parsing
    /// starts at `tableIndex`. C `Host_Error` becomes `Err(..)`.
    /// When `delta_init` is set (local game) the field is read but not added.
    pub fn Delta_ParseTableField(&mut self, msg: &mut Sizebuf) -> Result<(), String> {
        let table_index = msg.BF_ReadUBitLong(4) as i32;
        let dt_idx = match self.Delta_FindStructByIndex(table_index) {
            Some(i) => i,
            None => return Err("Delta_ParseTableField: not initialized".to_string()),
        };
        let name_index = msg.BF_ReadUBitLong(8) as i32;
        if !(name_index >= 0 && name_index < self.tables[dt_idx].maxFields) {
            return Err("Delta_ParseTableField: wrong nameIndex".to_string());
        }
        let p_name: &'static str = self.tables[dt_idx].pInfo[name_index as usize].name;
        let p_table_name: &'static str = self.tables[dt_idx].pName;
        let flags = msg.BF_ReadUBitLong(10) as i32;
        let bits = msg.BF_ReadUBitLong(5) as i32 + 1;
        let mut mul: f32 = 1.0;
        let mut post_mul: f32 = 1.0;
        if msg.BF_ReadOneBit() != 0 {
            mul = msg.BF_ReadFloat();
        }
        if msg.BF_ReadOneBit() != 0 {
            post_mul = msg.BF_ReadFloat();
        }
        if self.delta_init {
            return Ok(());
        }
        self.Delta_AddField(p_table_name, p_name, flags, bits, mul, post_mul);
        Ok(())
    }

    /// `Delta_ParseField` — one `DEFINE_DELTA(...)` / `DEFINE_DELTA_POST(...)`.
    /// Returns false on any malformed token (C logs `D_ERROR` and continues).
    pub fn Delta_ParseField(
        &self,
        parser: &mut ScriptParser,
        p_info: &[DeltaFieldInfo],
        p_field: &mut DeltaField,
        b_post: bool,
    ) -> bool {
        let token = match parser.COM_ParseFile() {
            Some(t) => t,
            None => return false,
        };
        if token != "(" {
            return false;
        }
        let token = match parser.COM_ParseFile() {
            Some(t) => t,
            None => return false,
        };
        let info = match Delta_FindFieldInfo(p_info, &token) {
            Some(i) => *i,
            None => return false,
        };
        let token = match parser.COM_ParseFile() {
            Some(t) => t,
            None => return false,
        };
        if token != "," {
            return false;
        }
        p_field.name = info.name;
        p_field.offset = info.offset;
        p_field.size = info.size;
        p_field.flags = 0;
        // flags until ','
        let mut last: String;
        loop {
            match parser.COM_ParseFile() {
                Some(t) => last = t,
                None => return false,
            }
            if last == "," {
                break;
            }
            if last == "|" {
                continue;
            }
            if last == "DT_BYTE" {
                p_field.flags |= DT_BYTE;
            } else if last == "DT_SHORT" {
                p_field.flags |= DT_SHORT;
            } else if last == "DT_FLOAT" {
                p_field.flags |= DT_FLOAT;
            } else if last == "DT_INTEGER" {
                p_field.flags |= DT_INTEGER;
            } else if last == "DT_ANGLE" {
                p_field.flags |= DT_ANGLE;
            } else if last == "DT_TIMEWINDOW_8" {
                p_field.flags |= DT_TIMEWINDOW_8;
            } else if last == "DT_TIMEWINDOW_BIG" {
                p_field.flags |= DT_TIMEWINDOW_BIG;
            } else if last == "DT_STRING" {
                p_field.flags |= DT_STRING;
            } else if last == "DT_SIGNED" {
                p_field.flags |= DT_SIGNED;
            }
            // unknown flag tokens are silently ignored (C)
        }
        if last != "," {
            return false;
        }
        let token = match parser.COM_ParseFile() {
            Some(t) => t,
            None => return false,
        };
        p_field.bits = q_atoi(&token);
        let token = match parser.COM_ParseFile() {
            Some(t) => t,
            None => return false,
        };
        if token != "," {
            return false;
        }
        let token = match parser.COM_ParseFile() {
            Some(t) => t,
            None => return false,
        };
        p_field.multiplier = q_atof(&token);
        if b_post {
            let token = match parser.COM_ParseFile() {
                Some(t) => t,
                None => return false,
            };
            if token != "," {
                return false;
            }
            let token = match parser.COM_ParseFile() {
                Some(t) => t,
                None => return false,
            };
            p_field.post_multiplier = q_atof(&token);
        } else {
            p_field.post_multiplier = 1.0f32;
        }
        let token = match parser.COM_ParseFile() {
            Some(t) => t,
            None => return false,
        };
        if token != ")" {
            return false;
        }
        // optional trailing ','
        let old_pos = parser.pos;
        match parser.COM_ParseFile() {
            Some(t) if t == "," => {}
            _ => parser.pos = old_pos,
        }
        true
    }

    /// `Delta_ParseTable` — assumes '{' already consumed.
    pub fn Delta_ParseTable(
        &mut self,
        parser: &mut ScriptParser,
        table: usize,
        encode_dll: &str,
        encode_func: &str,
    ) {
        self.tables[table].pFields.clear();
        let p_info: &'static [DeltaFieldInfo] = self.tables[table].pInfo;
        loop {
            let token = match parser.COM_ParseFile() {
                Some(t) => t,
                None => break,
            };
            if token == "DEFINE_DELTA" {
                let mut f = DeltaField::default();
                if self.Delta_ParseField(parser, p_info, &mut f, false) {
                    self.tables[table].pFields.push(f);
                }
            } else if token == "DEFINE_DELTA_POST" {
                let mut f = DeltaField::default();
                if self.Delta_ParseField(parser, p_info, &mut f, true) {
                    self.tables[table].pFields.push(f);
                }
            } else if token.starts_with('}') {
                break;
            }
            // other tokens ignored (C)
        }
        // Q_strncpy(funcName, encodeFunc, 32)
        {
            let mut dst = [0u8; 32];
            let src = encode_func.as_bytes();
            let n = core::cmp::min(src.len(), 31);
            dst[..n].copy_from_slice(&src[..n]);
            dst[n] = 0;
            self.tables[table].funcName = dst;
        }
        self.tables[table].customEncode = if q_stricmp(encode_dll, "none") {
            CUSTOM_NONE
        } else if q_stricmp(encode_dll, "gamedll") {
            CUSTOM_SERVER_ENCODE
        } else if q_stricmp(encode_dll, "clientdll") {
            CUSTOM_CLIENT_ENCODE
        } else {
            self.tables[table].customEncode
        };
        self.tables[table].bInitialized = true;
    }

    /// `Delta_InitFields` over script text (C loads `delta.lst` from the VFS;
    /// `Sys_Error` becomes `Err(..)`). Afterwards the required event velocity
    /// fields are added, exactly as in C.
    pub fn Delta_InitFields(&mut self, script: &[u8]) -> Result<(), String> {
        let mut parser = ScriptParser::new(script);
        while let Some(token) = parser.COM_ParseFile() {
            let dt_idx = match self.Delta_FindStruct(&token) {
                Some(i) => i,
                None => return Err(format!("delta.lst: unknown struct {}", token)),
            };
            let encode_dll = parser.COM_ParseFile().unwrap_or_default();
            let encode_func: String;
            if q_stricmp(&encode_dll, "none") {
                encode_func = "null".to_string();
            } else {
                encode_func = parser.COM_ParseFile().unwrap_or_default();
            }
            let tok = parser.COM_ParseFile().unwrap_or_default();
            if !tok.starts_with('{') {
                return Err(format!(
                    "delta.lst: missing '{{' in section {}",
                    self.tables[dt_idx].pName
                ));
            }
            self.Delta_ParseTable(&mut parser, dt_idx, &encode_dll, &encode_func);
        }
        self.Delta_AddField("event_t", "velocity[0]", DT_SIGNED | DT_FLOAT, 16, 8.0f32, 1.0f32);
        self.Delta_AddField("event_t", "velocity[1]", DT_SIGNED | DT_FLOAT, 16, 8.0f32, 1.0f32);
        self.Delta_AddField("event_t", "velocity[2]", DT_SIGNED | DT_FLOAT, 16, 8.0f32, 1.0f32);
        Ok(())
    }

    /// Built-in `movevars_t` defaults from `Delta_Init` (extracted for tests).
    /// `large_coord` replaces `host.features & ENGINE_WRITE_LARGE_COORD`.
    pub fn add_default_movevars_fields(&mut self, large_coord: bool) {
        let s = "movevars_t";
        self.Delta_AddField(s, "gravity", DT_FLOAT | DT_SIGNED, 16, 8.0f32, 1.0f32);
        self.Delta_AddField(s, "stopspeed", DT_FLOAT | DT_SIGNED, 16, 8.0f32, 1.0f32);
        self.Delta_AddField(s, "maxspeed", DT_FLOAT | DT_SIGNED, 16, 8.0f32, 1.0f32);
        self.Delta_AddField(s, "spectatormaxspeed", DT_FLOAT | DT_SIGNED, 16, 8.0f32, 1.0f32);
        self.Delta_AddField(s, "accelerate", DT_FLOAT | DT_SIGNED, 16, 8.0f32, 1.0f32);
        self.Delta_AddField(s, "airaccelerate", DT_FLOAT | DT_SIGNED, 16, 8.0f32, 1.0f32);
        self.Delta_AddField(s, "wateraccelerate", DT_FLOAT | DT_SIGNED, 16, 8.0f32, 1.0f32);
        self.Delta_AddField(s, "friction", DT_FLOAT | DT_SIGNED, 16, 8.0f32, 1.0f32);
        self.Delta_AddField(s, "edgefriction", DT_FLOAT | DT_SIGNED, 16, 8.0f32, 1.0f32);
        self.Delta_AddField(s, "waterfriction", DT_FLOAT | DT_SIGNED, 16, 8.0f32, 1.0f32);
        self.Delta_AddField(s, "bounce", DT_FLOAT | DT_SIGNED, 16, 8.0f32, 1.0f32);
        self.Delta_AddField(s, "stepsize", DT_FLOAT | DT_SIGNED, 16, 16.0f32, 1.0f32);
        self.Delta_AddField(s, "maxvelocity", DT_FLOAT | DT_SIGNED, 16, 8.0f32, 1.0f32);
        if large_coord {
            self.Delta_AddField(s, "zmax", DT_FLOAT | DT_SIGNED, 18, 1.0f32, 1.0f32);
        } else {
            self.Delta_AddField(s, "zmax", DT_FLOAT | DT_SIGNED, 16, 1.0f32, 1.0f32);
        }
        self.Delta_AddField(s, "waveHeight", DT_FLOAT | DT_SIGNED, 16, 16.0f32, 8.0f32);
        self.Delta_AddField(s, "skyName", DT_STRING, 1, 1.0f32, 1.0f32);
        self.Delta_AddField(s, "footsteps", DT_INTEGER, 1, 1.0f32, 1.0f32);
        self.Delta_AddField(s, "rollangle", DT_FLOAT | DT_SIGNED, 16, 32.0f32, 1.0f32);
        self.Delta_AddField(s, "rollspeed", DT_FLOAT | DT_SIGNED, 16, 8.0f32, 1.0f32);
        self.Delta_AddField(s, "skycolor_r", DT_FLOAT | DT_SIGNED, 12, 1.0f32, 1.0f32);
        self.Delta_AddField(s, "skycolor_g", DT_FLOAT | DT_SIGNED, 12, 1.0f32, 1.0f32);
        self.Delta_AddField(s, "skycolor_b", DT_FLOAT | DT_SIGNED, 12, 1.0f32, 1.0f32);
        self.Delta_AddField(s, "skyvec_x", DT_FLOAT | DT_SIGNED, 16, 32.0f32, 1.0f32);
        self.Delta_AddField(s, "skyvec_y", DT_FLOAT | DT_SIGNED, 16, 32.0f32, 1.0f32);
        self.Delta_AddField(s, "skyvec_z", DT_FLOAT | DT_SIGNED, 16, 32.0f32, 1.0f32);
        self.Delta_AddField(s, "skydir_x", DT_FLOAT | DT_SIGNED, 16, 32.0f32, 1.0f32);
        self.Delta_AddField(s, "skydir_y", DT_FLOAT | DT_SIGNED, 16, 32.0f32, 1.0f32);
        self.Delta_AddField(s, "skydir_z", DT_FLOAT | DT_SIGNED, 16, 32.0f32, 1.0f32);
        self.Delta_AddField(s, "skyangle", DT_ANGLE, 16, 1.0f32, 1.0f32);
        self.Delta_AddField(s, "wateralpha", DT_FLOAT | DT_SIGNED, 16, 32.0f32, 1.0f32);
        self.Delta_AddField(s, "fog_settings", DT_INTEGER, 32, 1.0f32, 1.0f32);
    }

    /// `Delta_Init` over script text (see `Delta_InitFields`); `large_coord`
    /// replaces `host.features & ENGINE_WRITE_LARGE_COORD`.
    pub fn Delta_Init(&mut self, script: &[u8], large_coord: bool) -> Result<(), String> {
        if self.delta_init {
            self.Delta_Shutdown();
        }
        self.Delta_InitFields(script)?;
        self.delta_init = true;
        let dt_idx = self.Delta_FindStruct("movevars_t").expect("Delta_Init: movevars_t missing");
        if self.tables[dt_idx].bInitialized {
            return Ok(());
        }
        self.add_default_movevars_fields(large_coord);
        self.tables[dt_idx].bInitialized = true;
        Ok(())
    }

    /// `Delta_Init` + `FS_LoadFile(DELTA_PATH)`: read a delta script (e.g.
    /// `delta.lst`) from the filesystem and parse it into the existing
    /// tables via [`Delta_Init`](Self::Delta_Init). A missing/unreadable
    /// file is `Err(..)` (C: `Sys_Error("DELTA_Load: couldn't load file ...")`),
    /// never a panic; `self` is left untouched in that case.
    pub fn Delta_InitFromFile(&mut self, path: &str, large_coord: bool) -> Result<(), String> {
        let script = delta_load_file(path)?;
        self.Delta_Init(&script, large_coord)
    }

    /// `Delta_InitClient`.
    pub fn Delta_InitClient(&mut self) {
        if self.delta_init {
            return;
        }
        let mut num_active = 0;
        for t in self.tables.iter_mut() {
            if !t.pFields.is_empty() {
                t.bInitialized = true;
                num_active += 1;
            }
        }
        if num_active > 0 {
            self.delta_init = true;
        }
    }

    /// `Delta_Shutdown`.
    pub fn Delta_Shutdown(&mut self) {
        if !self.delta_init {
            return;
        }
        for t in self.tables.iter_mut() {
            t.pFields.clear();
            t.customEncode = CUSTOM_NONE;
            t.userCallback = None;
            t.funcName = [0u8; 32];
            t.bInitialized = false;
        }
        self.delta_init = false;
    }

    /// `Delta_AddEncoder` (game-DLL interface). Returns false if the encoder
    /// name is unknown, the table is uninitialized, or custom encoding is off.
    pub fn Delta_AddEncoder(&mut self, name: &str, encode_func: DeltaEncodeFn) -> bool {
        let dt_idx = match self.Delta_FindStructByEncoder(name) {
            Some(i) => i,
            None => return false,
        };
        if !self.tables[dt_idx].bInitialized {
            return false;
        }
        if self.tables[dt_idx].customEncode == CUSTOM_NONE {
            return false;
        }
        self.tables[dt_idx].userCallback = Some(encode_func);
        true
    }

    // -- internal loop helpers ----------------------------------------------
    fn table_or_panic(&self, name: &str, ctx: &str) -> usize {
        match self.Delta_FindStruct(name) {
            Some(i) if self.tables[i].bInitialized => i,
            _ => panic!("{}: delta not initialized!", ctx),
        }
    }
    fn write_all_fields(
        &mut self,
        msg: &mut Sizebuf,
        table: usize,
        from: &[u8],
        to: &[u8],
        timebase: f32,
    ) -> i32 {
        self.Delta_CustomEncode(table, from, to);
        let fields = self.tables[table].pFields.clone();
        let mut num_changes = 0;
        for f in fields.iter() {
            if Delta_WriteField(msg, f, from, to, timebase) {
                num_changes += 1;
            }
        }
        num_changes
    }
    fn read_all_fields(&self, msg: &mut Sizebuf, table: usize, from: &[u8], to: &mut [u8], timebase: f32) {
        // *to = *from (struct copy; buffers are expected to be the same size)
        let n = core::cmp::min(from.len(), to.len());
        to[..n].copy_from_slice(&from[..n]);
        let fields = self.tables[table].pFields.clone();
        for f in fields.iter() {
            Delta_ReadField(msg, f, from, to, timebase);
        }
    }

    // -- MSG_* wrappers (byte slices instead of struct pointers) ------------

    /// `MSG_WriteDeltaUsercmd`.
    pub fn MSG_WriteDeltaUsercmd(&mut self, msg: &mut Sizebuf, from: &[u8], to: &[u8]) {
        let t = self.table_or_panic("usercmd_t", "MSG_WriteDeltaUsercmd");
        self.write_all_fields(msg, t, from, to, 0.0);
    }
    /// `MSG_ReadDeltaUsercmd`.
    pub fn MSG_ReadDeltaUsercmd(&self, msg: &mut Sizebuf, from: &[u8], to: &mut [u8]) {
        let t = self.table_or_panic("usercmd_t", "MSG_ReadDeltaUsercmd");
        self.read_all_fields(msg, t, from, to, 0.0);
    }
    /// `MSG_WriteDeltaEvent`.
    pub fn MSG_WriteDeltaEvent(&mut self, msg: &mut Sizebuf, from: &[u8], to: &[u8]) {
        let t = self.table_or_panic("event_t", "MSG_WriteDeltaEvent");
        self.write_all_fields(msg, t, from, to, 0.0);
    }
    /// `MSG_ReadDeltaEvent`.
    pub fn MSG_ReadDeltaEvent(&self, msg: &mut Sizebuf, from: &[u8], to: &mut [u8]) {
        let t = self.table_or_panic("event_t", "MSG_ReadDeltaEvent");
        self.read_all_fields(msg, t, from, to, 0.0);
    }
    /// `MSG_WriteDeltaMovevars`: writes `svc_deltamovevars` first; when nothing
    /// changed the whole message is rewound (`BF_SeekToBit(startBit)`) and
    /// false is returned.
    pub fn MSG_WriteDeltaMovevars(&mut self, msg: &mut Sizebuf, from: &[u8], to: &[u8]) -> bool {
        let t = self.table_or_panic("movevars_t", "MSG_WriteDeltaMovevars");
        let start_bit = msg.i_cur_bit;
        self.Delta_CustomEncode(t, from, to);
        msg.BF_WriteByte(svc_deltamovevars as i32);
        let fields = self.tables[t].pFields.clone();
        let mut num_changes = 0;
        for f in fields.iter() {
            if Delta_WriteField(msg, f, from, to, 0.0) {
                num_changes += 1;
            }
        }
        if num_changes == 0 {
            msg.BF_SeekToBit(start_bit);
            return false;
        }
        true
    }
    /// `MSG_ReadDeltaMovevars`. The `svc_deltamovevars` byte is consumed by the
    /// dispatcher in C before this call — same here.
    pub fn MSG_ReadDeltaMovevars(&self, msg: &mut Sizebuf, from: &[u8], to: &mut [u8]) {
        let t = self.table_or_panic("movevars_t", "MSG_ReadDeltaMovevars");
        self.read_all_fields(msg, t, from, to, 0.0);
    }
    /// `MSG_WriteClientData`.
    pub fn MSG_WriteClientData(&mut self, msg: &mut Sizebuf, from: &[u8], to: &[u8], timebase: f32) {
        let t = self.table_or_panic("clientdata_t", "MSG_WriteClientData");
        self.write_all_fields(msg, t, from, to, timebase);
    }
    /// `MSG_ReadClientData`.
    pub fn MSG_ReadClientData(&self, msg: &mut Sizebuf, from: &[u8], to: &mut [u8], timebase: f32) {
        let t = self.table_or_panic("clientdata_t", "MSG_ReadClientData");
        self.read_all_fields(msg, t, from, to, timebase);
    }
    /// `MSG_WriteWeaponData`: 1-bit present flag + index (MAX_WEAPON_BITS);
    /// rewound when nothing changed.
    pub fn MSG_WriteWeaponData(
        &mut self,
        msg: &mut Sizebuf,
        from: &[u8],
        to: &[u8],
        timebase: f32,
        index: i32,
    ) {
        let t = self.table_or_panic("weapon_data_t", "MSG_WriteWeaponData");
        self.Delta_CustomEncode(t, from, to);
        let start_bit = msg.i_cur_bit;
        msg.BF_WriteOneBit(1);
        msg.BF_WriteUBitLong(index as u32, MAX_WEAPON_BITS);
        let fields = self.tables[t].pFields.clone();
        let mut num_changes = 0;
        for f in fields.iter() {
            if Delta_WriteField(msg, f, from, to, timebase) {
                num_changes += 1;
            }
        }
        if num_changes == 0 {
            msg.BF_SeekToBit(start_bit);
        }
    }
    /// `MSG_ReadWeaponData`. The present-bit + index are read by the caller in
    /// C (cl_parse) before this call — same here.
    pub fn MSG_ReadWeaponData(&self, msg: &mut Sizebuf, from: &[u8], to: &mut [u8], timebase: f32) {
        let t = self.table_or_panic("weapon_data_t", "MSG_ReadWeaponData");
        self.read_all_fields(msg, t, from, to, timebase);
    }
    /// `MSG_WriteDeltaEntity`. `to == None` is a remove message.
    /// `max_edicts` replaces `GI->max_edicts` (engine global) — NEEDS.
    pub fn MSG_WriteDeltaEntity(
        &mut self,
        from: Option<&[u8]>,
        to: Option<&[u8]>,
        msg: &mut Sizebuf,
        force: bool,
        player: bool,
        timebase: f32,
        max_edicts: i32,
    ) {
        if to.is_none() {
            let from = match from {
                Some(f) => f,
                None => return,
            };
            msg.BF_WriteWord(rd_i32(from, ENT_NUMBER_OFFSET as i32));
            // 0: keep alive, update follows; 1: remove from delta (keep state);
            // 2: completely remove from server
            let remove_type = if force { 2 } else { 1 };
            msg.BF_WriteUBitLong(remove_type, 2);
            return;
        }
        let to = to.unwrap();
        let from = from.unwrap_or(&[]);
        let start_bit = msg.i_cur_bit;
        let number = rd_i32(to, ENT_NUMBER_OFFSET as i32);
        if number < 0 || number >= max_edicts {
            return;
        }
        msg.BF_WriteWord(number);
        msg.BF_WriteUBitLong(0, 2); // alive
        let to_type = rd_i32(to, ENT_ENTITY_TYPE_OFFSET as i32);
        let from_type = rd_i32(from, ENT_ENTITY_TYPE_OFFSET as i32);
        if to_type != from_type {
            msg.BF_WriteOneBit(1);
            msg.BF_WriteUBitLong(to_type as u32, 2);
        } else {
            msg.BF_WriteOneBit(0);
        }
        let table_name = if to_type == ENTITY_NORMAL {
            if player { "entity_state_player_t" } else { "entity_state_t" }
        } else if to_type == ENTITY_BEAM {
            "custom_entity_state_t"
        } else {
            panic!("MSG_WriteDeltaEntity: no delta table for entityType={}", to_type);
        };
        let t = self.table_or_panic(table_name, "MSG_WriteDeltaEntity");
        let num_changes = self.write_all_fields(msg, t, from, to, timebase);
        if num_changes == 0 && !force {
            msg.BF_SeekToBit(start_bit);
        }
    }
    /// `MSG_ReadDeltaEntity`. The entity number word is read by the caller in
    /// C (packetentities) before this call — same here (`number` param).
    /// `max_entities` replaces `clgame.maxEntities` (engine global) — NEEDS.
    /// Returns true when a delta update was parsed (incl. the C "broken delta" path).
    pub fn MSG_ReadDeltaEntity(
        &self,
        msg: &mut Sizebuf,
        from: &[u8],
        to: &mut [u8],
        number: i32,
        player: bool,
        timebase: f32,
        max_entities: i32,
    ) -> bool {
        if number < 0 || number >= max_entities {
            return false;
        }
        self.read_all_fields_entity_header(msg, from, to, number, player, timebase, max_entities)
    }
    fn read_all_fields_entity_header(
        &self,
        msg: &mut Sizebuf,
        from: &[u8],
        to: &mut [u8],
        number: i32,
        player: bool,
        timebase: f32,
        _max_entities: i32,
    ) -> bool {
        let n = core::cmp::min(from.len(), to.len());
        to[..n].copy_from_slice(&from[..n]);
        wr_u32(to, ENT_NUMBER_OFFSET as i32, number as u32);
        let remove_type = msg.BF_ReadUBitLong(2) as i32;
        if remove_type != 0 {
            for byte in to.iter_mut() {
                *byte = 0;
            }
            if remove_type & 1 != 0 {
                return false;
            }
            if remove_type & 2 != 0 {
                wr_u32(to, ENT_NUMBER_OFFSET as i32, (-1i32) as u32);
                return false;
            }
            return false;
        }
        if msg.BF_ReadOneBit() != 0 {
            let ty = msg.BF_ReadUBitLong(2) as i32;
            wr_u32(to, ENT_ENTITY_TYPE_OFFSET as i32, ty as u32);
        }
        let to_type = rd_i32(to, ENT_ENTITY_TYPE_OFFSET as i32);
        let table_name = if to_type == ENTITY_BEAM {
            "custom_entity_state_t"
        } else if player {
            "entity_state_player_t"
        } else {
            "entity_state_t"
        };
        let t = match self.Delta_FindStruct(table_name) {
            Some(i) if self.tables[i].bInitialized => i,
            _ => return true, // broken delta: C logs and returns "parsed"
        };
        let fields = self.tables[t].pFields.clone();
        for f in fields.iter() {
            Delta_ReadField(msg, f, from, to, timebase);
        }
        true
    }
}

/// `FS_LoadFile(path)` from `Delta_InitFields` in C, over `std::fs`:
/// read a whole delta script (in C `DELTA_PATH` = `"delta.lst"`) into
/// memory for [`DeltaState::Delta_Init`] / [`DeltaState::Delta_InitFields`].
/// A missing/unreadable file is `Err(..)` mirroring C
/// `Sys_Error("DELTA_Load: couldn't load file %s")` — never a panic.
pub fn delta_load_file(path: &str) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|e| format!("DELTA_Load: couldn't load file {}: {}", path, e))
}

/// Backwards-compatible wrapper kept from the original port stub: same
/// `std::fs` read as [`delta_load_file`], but the infallible `Vec<u8>`
/// signature yields an empty script on error instead of `Err(..)`
/// (empty script == `Delta_Init(b"", ..)` defaults). New code should
/// prefer [`delta_load_file`] / [`DeltaState::Delta_InitFromFile`].
pub fn delta_load_file_stub(path: &str) -> Vec<u8> {
    delta_load_file(path).unwrap_or_default()
}

/// Struct size helpers for byte-buffer callers (same sizes the C offsets assume).
pub const USERCMD_SIZE: usize = core::mem::size_of::<Usercmd>();
pub const EVENT_ARGS_SIZE: usize = core::mem::size_of::<EventArgs>();
pub const MOVE_VARS_SIZE: usize = core::mem::size_of::<Movevars>();
pub const CLIENTDATA_SIZE: usize = core::mem::size_of::<Clientdata>();
pub const WEAPON_DATA_SIZE: usize = core::mem::size_of::<WeaponData>();
pub const ENTITY_STATE_SIZE: usize = core::mem::size_of::<EntityState>();

#[cfg(test)]
mod unit {
    use super::*;

    #[test]
    fn clamp_table() {
        // bits=1 unsigned/signed both bound(0,(byte)v,1)
        assert_eq!(Delta_ClampIntegerField(250, false, 1), 1);
        assert_eq!(Delta_ClampIntegerField(0, true, 1), 0);
        assert_eq!(Delta_ClampIntegerField(-5, true, 1), 1); // (byte)(-5)=251, bound(0,251,1)=1
    }
    #[test]
    fn clamp_signed_unsigned() {
        assert_eq!(Delta_ClampIntegerField(100, true, 4), 7);
        assert_eq!(Delta_ClampIntegerField(-100, true, 4), -8);
        assert_eq!(Delta_ClampIntegerField(100, false, 4), 15);
        assert_eq!(Delta_ClampIntegerField(-1, false, 4), 15); // (word)-1=65535 -> max
        assert_eq!(Delta_ClampIntegerField(70000, true, 16), 4464); // (short)70000 = 4464, in range
    }
    #[test]
    fn qrint_semantics() {
        assert_eq!(q_rint(2.5), 3);
        assert_eq!(q_rint(-2.5), -3);
        assert_eq!(q_rint(2.49), 2);
        assert_eq!(q_rint(-2.49), -2);
        assert_eq!(q_rint(0.0), 0);
    }
    #[test]
    fn tables_sizes() {
        assert_eq!(CMD_FIELDS.len(), 16);
        assert_eq!(PM_FIELDS.len(), 31);
        assert_eq!(EV_FIELDS.len(), 18);
        assert_eq!(WD_FIELDS.len(), 22);
        assert_eq!(CD_FIELDS.len(), 56);
        assert_eq!(ENT_FIELDS.len(), 91);
        let st = DeltaState::new();
        assert_eq!(st.Delta_NumTables(), 8);
        assert_eq!(st.Delta_FindStructByIndex(0), Some(0));
        assert_eq!(st.Delta_FindStructByIndex(8), None);
        assert_eq!(st.Delta_FindStruct("ENTITY_STATE_T"), Some(5));
    }
    #[test]
    fn sizebuf_signed_exact_bytes() {
        let mut data = [0u8; 8];
        {
            let mut bf = Sizebuf::new(&mut data, None);
            bf.BF_WriteSBitLong(-1, 4); // low3 of 0x7fffffff = 111, sign 1 -> 0b1111
            bf.BF_WriteSBitLong(3, 4); // low3 = 011, sign 0 -> next 4 bits 0011
        }
        assert_eq!(data[0], 0x3F); // bits: 1111 | 0011 << 4 = 0x3F
        let mut bf = Sizebuf::new(&mut data, None);
        assert_eq!(bf.BF_ReadSBitLong(4), -1);
        assert_eq!(bf.BF_ReadSBitLong(4), 3);
    }
    #[test]
    fn parser_tokens() {
        let mut p = ScriptParser::new(b" // cmt\n DEFINE_DELTA( origin[0], DT_FLOAT|DT_SIGNED, 16, 8.0 ), \"a b\" rest");
        assert_eq!(p.COM_ParseFile().unwrap(), "DEFINE_DELTA");
        assert_eq!(p.COM_ParseFile().unwrap(), "(");
        assert_eq!(p.COM_ParseFile().unwrap(), "origin[0]");
        assert_eq!(p.COM_ParseFile().unwrap(), ",");
        assert_eq!(p.COM_ParseFile().unwrap(), "DT_FLOAT|DT_SIGNED"); // '|' is NOT a single-char token in COM_ParseFile
        assert_eq!(p.COM_ParseFile().unwrap(), ",");
        assert_eq!(p.COM_ParseFile().unwrap(), "16");
        assert_eq!(p.COM_ParseFile().unwrap(), ",");
        assert_eq!(p.COM_ParseFile().unwrap(), "8.0");
        assert_eq!(p.COM_ParseFile().unwrap(), ")");
        assert_eq!(p.COM_ParseFile().unwrap(), ",");
        assert_eq!(p.COM_ParseFile().unwrap(), "a b");
        assert_eq!(p.COM_ParseFile().unwrap(), "rest");
        assert_eq!(p.COM_ParseFile(), None);
    }
}
