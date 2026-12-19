use std::mem::{offset_of, size_of};
use std::os::raw::{c_char, c_float, c_int};
use w1_b013::*;

#[test]
fn version_constant() {
    assert_eq!(EVENT_API_VERSION, 1);
    assert_eq!(EVENT_API_VERSION as c_int, 1);
}

#[test]
fn default_is_all_none() {
    let api = event_api_t::default();
    assert_eq!(api.version, 0);
    assert!(api.EV_PlaySound.is_none());
    assert!(api.EV_StopSound.is_none());
    assert!(api.EV_FindModelIndex.is_none());
    assert!(api.EV_IsLocal.is_none());
    assert!(api.EV_LocalPlayerDucking.is_none());
    assert!(api.EV_LocalPlayerViewheight.is_none());
    assert!(api.EV_LocalPlayerBounds.is_none());
    assert!(api.EV_IndexFromTrace.is_none());
    assert!(api.EV_GetPhysent.is_none());
    assert!(api.EV_SetUpPlayerPrediction.is_none());
    assert!(api.EV_PushPMStates.is_none());
    assert!(api.EV_PopPMStates.is_none());
    assert!(api.EV_SetSolidPlayers.is_none());
    assert!(api.EV_SetTraceHull.is_none());
    assert!(api.EV_PlayerTrace.is_none());
    assert!(api.EV_WeaponAnimation.is_none());
    assert!(api.EV_PrecacheEvent.is_none());
    assert!(api.EV_PlaybackEvent.is_none());
    assert!(api.EV_TraceTexture.is_none());
    assert!(api.EV_StopAllSounds.is_none());
    assert!(api.EV_KillEvents.is_none());
    assert!(api.EV_IndexForEvent.is_none());
    assert!(api.EV_EventForIndex.is_none());
    assert!(api.EV_PlayerTraceExt.is_none());
    assert!(api.EV_SoundForIndex.is_none());
    assert!(api.EV_TraceSurface.is_none());
}

#[cfg(target_pointer_width = "64")]
#[test]
fn layout_64() {
    // version(4) + padding(4) + 26 fn pointers * 8 = 216
    assert_eq!(size_of::<event_api_t>(), 216);
    assert_eq!(offset_of!(event_api_t, version), 0);
    assert_eq!(offset_of!(event_api_t, EV_PlaySound), 8);
    assert_eq!(offset_of!(event_api_t, EV_StopSound), 16);
    assert_eq!(offset_of!(event_api_t, EV_KillEvents), 8 + 20 * 8);
    assert_eq!(offset_of!(event_api_t, EV_IndexForEvent), 8 + 21 * 8);
    assert_eq!(offset_of!(event_api_t, EV_PlayerTraceExt), 8 + 23 * 8);
    assert_eq!(offset_of!(event_api_t, EV_TraceSurface), 8 + 25 * 8);
    assert_eq!(size_of::<Option<unsafe extern "C" fn()>>(), 8);
}

#[cfg(target_pointer_width = "32")]
#[test]
fn layout_32() {
    assert_eq!(size_of::<event_api_t>(), 4 + 26 * 4);
    assert_eq!(offset_of!(event_api_t, version), 0);
    assert_eq!(offset_of!(event_api_t, EV_PlaySound), 4);
    assert_eq!(offset_of!(event_api_t, EV_TraceSurface), 4 + 25 * 4);
}

unsafe extern "C" fn fake_is_local(playernum: c_int) -> c_int {
    if playernum == 1 { 1 } else { 0 }
}

unsafe extern "C" fn fake_ignore(_pe: *mut physent_s) -> c_int {
    0
}

unsafe extern "C" fn fake_trace_ext(
    _start: *mut c_float,
    _end: *mut c_float,
    _flags: c_int,
    pfn_ignore: Option<unsafe extern "C" fn(*mut physent_s) -> c_int>,
    _tr: *mut pmtrace_s,
) {
    // nested callback must be assignable / callable through Option
    if let Some(f) = pfn_ignore {
        let _ = unsafe { f(std::ptr::null_mut()) };
    }
}

#[test]
fn assign_and_call_callbacks() {
    let mut api = event_api_t {
        version: EVENT_API_VERSION,
        ..Default::default()
    };
    api.EV_IsLocal = Some(fake_is_local);
    api.EV_PlayerTraceExt = Some(fake_trace_ext);

    // SAFETY: fake_is_local is a plain C-ABI fn with no pointer args.
    let is_local = api.EV_IsLocal.expect("set above");
    assert_eq!(unsafe { is_local(1) }, 1);
    assert_eq!(unsafe { is_local(2) }, 0);

    // SAFETY: null vec/trace pointers are only forwarded (never dereffed
    // by fake_trace_ext); nested ignore callback is Some(fake_ignore).
    let trace_ext = api.EV_PlayerTraceExt.expect("set above");
    unsafe {
        trace_ext(
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            0,
            Some(fake_ignore),
            std::ptr::null_mut(),
        )
    };

    let _name: *const c_char = std::ptr::null();
    let _ = api.EV_SoundForIndex;
}

#[test]
fn opaque_stubs_are_pointer_sized_refs() {
    assert_eq!(size_of::<*mut pmtrace_s>(), size_of::<usize>());
    assert_eq!(size_of::<*mut physent_s>(), size_of::<usize>());
    assert_eq!(size_of::<*const edict_s>(), size_of::<usize>());
    assert_eq!(size_of::<*mut msurface_s>(), size_of::<usize>());
    let _a: pmtrace_t = pmtrace_s::default();
    let _b: physent_t = physent_t::default();
    let _c: edict_t = edict_t::default();
    let _d: msurface_t = msurface_t::default();
    let _s: event_api_s = event_api_t::default();
}
