//! Port of `xash3d/common/ivoicetweak.h` (40 lines).
//!
//! C function-pointer table `IVoiceTweak` is ported as `#[repr(C)]` struct
//! whose fields are `Option<unsafe extern "C" fn(...)>` instead of raw
//! (necessarily non-null in C) pointers. `None` corresponds to a NULL
//! pointer in C.
//!
//! # SAFETY (for callers constructing / invoking a table)
//! A non-`None` entry must point to a real `extern "C"` function with
//! exactly the alias signature below, honouring the C contract:
//! * `StartVoiceTweakMode` returns `0` on error (see header);
//! * `SetControlFloat` / `GetControlFloat` values are in `0.0..=1.0`;
//! * only defined [`VoiceTweakControl`] variants may be passed (convert
//!   raw integers with [`TryFrom<i32>`] first, never transmute arbitrary ints);
//! * voice tweak mode echoes the user's voice locally without sending to
//!   the server, so Start/End should be paired as in the original engine code.
//! Check a field is `Some` before calling it; invoking through a null
//! C pointer would be UB.

use std::ffi::c_int;

/// Voice control identifiers (`VoiceTweakControl` in C, values `0..=1`).
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(non_camel_case_types)]
pub enum VoiceTweakControl {
    /// Microphone volume. Values `0.0..=1.0`.
    MicrophoneVolume = 0,
    /// Other-speaker scale: how loud other players are. Values `0.0..=1.0`.
    OtherSpeakerScale = 1,
}

impl VoiceTweakControl {
    /// All variants, in C discriminant order.
    pub const ALL: [Self; 2] = [Self::MicrophoneVolume, Self::OtherSpeakerScale];

    /// C discriminant (`0` or `1`).
    pub const fn as_i32(self) -> i32 {
        self as i32
    }
}

impl Default for VoiceTweakControl {
    fn default() -> Self {
        Self::MicrophoneVolume
    }
}

impl From<VoiceTweakControl> for i32 {
    fn from(v: VoiceTweakControl) -> Self {
        v.as_i32()
    }
}

impl TryFrom<i32> for VoiceTweakControl {
    type Error = ();
    fn try_from(v: i32) -> Result<Self, Self::Error> {
        match v {
            0 => Ok(Self::MicrophoneVolume),
            1 => Ok(Self::OtherSpeakerScale),
            _ => Err(()),
        }
    }
}

/// `int (*)(void)` — turns voice tweak mode on. Returns `0` on error.
pub type StartVoiceTweakModeFn = unsafe extern "C" fn() -> c_int;
/// `void (*)(void)` — turns voice tweak mode off.
pub type EndVoiceTweakModeFn = unsafe extern "C" fn();
/// `void (*)(VoiceTweakControl, float)` — value in `0.0..=1.0`.
pub type SetControlFloatFn = unsafe extern "C" fn(VoiceTweakControl, f32);
/// `float (*)(VoiceTweakControl)` — value in `0.0..=1.0`.
pub type GetControlFloatFn = unsafe extern "C" fn(VoiceTweakControl) -> f32;
/// `int (*)(void)`.
pub type GetSpeakingVolumeFn = unsafe extern "C" fn() -> c_int;

/// Voice tweak controls table (`struct IVoiceTweak_s` / `IVoiceTweak` in C).
/// Field order preserved exactly from the header.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
#[allow(non_snake_case)]
pub struct IVoiceTweak {
    /// Turn voice tweak mode on. Returns `0` on error.
    pub StartVoiceTweakMode: Option<StartVoiceTweakModeFn>,
    /// Turn voice tweak mode off.
    pub EndVoiceTweakMode: Option<EndVoiceTweakModeFn>,
    /// Set a control value (`0.0..=1.0`).
    pub SetControlFloat: Option<SetControlFloatFn>,
    /// Get a control value (`0.0..=1.0`).
    pub GetControlFloat: Option<GetControlFloatFn>,
    pub GetSpeakingVolume: Option<GetSpeakingVolumeFn>,
}

impl IVoiceTweak {
    /// All-`None` table, equivalent to a zeroed C `IVoiceTweak`.
    pub const EMPTY: Self = Self {
        StartVoiceTweakMode: None,
        EndVoiceTweakMode: None,
        SetControlFloat: None,
        GetControlFloat: None,
        GetSpeakingVolume: None,
    };
}
