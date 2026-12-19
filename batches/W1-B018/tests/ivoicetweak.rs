use std::ffi::c_int;
use std::sync::atomic::{AtomicI32, Ordering};

use w1_b018::{
    GetControlFloatFn, IVoiceTweak, SetControlFloatFn, VoiceTweakControl,
};

#[test]
fn enum_values_match_c() {
    assert_eq!(VoiceTweakControl::MicrophoneVolume as i32, 0);
    assert_eq!(VoiceTweakControl::OtherSpeakerScale as i32, 1);
    assert_eq!(VoiceTweakControl::ALL.len(), 2);
    assert_eq!(VoiceTweakControl::ALL[0], VoiceTweakControl::MicrophoneVolume);
    assert_eq!(VoiceTweakControl::ALL[1], VoiceTweakControl::OtherSpeakerScale);
    assert_eq!(VoiceTweakControl::default(), VoiceTweakControl::MicrophoneVolume);
    assert_eq!(i32::from(VoiceTweakControl::OtherSpeakerScale), 1);
    assert_eq!(
        VoiceTweakControl::try_from(0),
        Ok(VoiceTweakControl::MicrophoneVolume)
    );
    assert_eq!(
        VoiceTweakControl::try_from(1),
        Ok(VoiceTweakControl::OtherSpeakerScale)
    );
    assert_eq!(VoiceTweakControl::try_from(2), Err(()));
    assert_eq!(VoiceTweakControl::try_from(-1), Err(()));
    assert_eq!(std::mem::size_of::<VoiceTweakControl>(), 4);
    assert_eq!(std::mem::align_of::<VoiceTweakControl>(), 4);
}

#[test]
fn table_layout_and_empty() {
    let t = IVoiceTweak::EMPTY;
    assert!(t.StartVoiceTweakMode.is_none());
    assert!(t.EndVoiceTweakMode.is_none());
    assert!(t.SetControlFloat.is_none());
    assert!(t.GetControlFloat.is_none());
    assert!(t.GetSpeakingVolume.is_none());
    assert_eq!(std::mem::size_of::<IVoiceTweak>(), 5 * std::mem::size_of::<usize>());
    // Field order = C order: offsets are 0, ptr, 2*ptr, 3*ptr, 4*ptr.
    let base = &t as *const IVoiceTweak as usize;
    let ptr = std::mem::size_of::<usize>();
    assert_eq!((&raw const t.StartVoiceTweakMode as usize) - base, 0);
    assert_eq!((&raw const t.EndVoiceTweakMode as usize) - base, ptr);
    assert_eq!((&raw const t.SetControlFloat as usize) - base, 2 * ptr);
    assert_eq!((&raw const t.GetControlFloat as usize) - base, 3 * ptr);
    assert_eq!((&raw const t.GetSpeakingVolume as usize) - base, 4 * ptr);
}

static MIC: AtomicI32 = AtomicI32::new(0); // stored as f32 bits
static SCALE: AtomicI32 = AtomicI32::new(0);
static SPEAKING: AtomicI32 = AtomicI32::new(7);
static STARTED: AtomicI32 = AtomicI32::new(0);
static ENDED: AtomicI32 = AtomicI32::new(0);

unsafe extern "C" fn start() -> c_int {
    STARTED.fetch_add(1, Ordering::SeqCst);
    1
}
unsafe extern "C" fn end() {
    ENDED.fetch_add(1, Ordering::SeqCst);
}
unsafe extern "C" fn set(c: VoiceTweakControl, v: f32) {
    let slot = match c {
        VoiceTweakControl::MicrophoneVolume => &MIC,
        VoiceTweakControl::OtherSpeakerScale => &SCALE,
    };
    slot.store(v.to_bits() as i32, Ordering::SeqCst);
}
unsafe extern "C" fn get(c: VoiceTweakControl) -> f32 {
    let slot = match c {
        VoiceTweakControl::MicrophoneVolume => &MIC,
        VoiceTweakControl::OtherSpeakerScale => &SCALE,
    };
    f32::from_bits(slot.load(Ordering::SeqCst) as u32)
}
unsafe extern "C" fn speaking() -> c_int {
    SPEAKING.load(Ordering::SeqCst)
}

#[test]
fn table_callbacks_roundtrip() {
    let set_fn: SetControlFloatFn = set;
    let get_fn: GetControlFloatFn = get;
    let t = IVoiceTweak {
        StartVoiceTweakMode: Some(start),
        EndVoiceTweakMode: Some(end),
        SetControlFloat: Some(set_fn),
        GetControlFloat: Some(get_fn),
        GetSpeakingVolume: Some(speaking),
    };
    // SAFETY: all entries are real extern "C" fns matching the aliases;
    // passed enum variants are defined ones, floats are within 0.0..=1.0.
    unsafe {
        assert_eq!(t.StartVoiceTweakMode.unwrap()(), 1);
        t.SetControlFloat
            .unwrap()(VoiceTweakControl::MicrophoneVolume, 0.5);
        t.SetControlFloat
            .unwrap()(VoiceTweakControl::OtherSpeakerScale, 0.25);
        assert_eq!(
            t.GetControlFloat.unwrap()(VoiceTweakControl::MicrophoneVolume),
            0.5
        );
        assert_eq!(
            t.GetControlFloat.unwrap()(VoiceTweakControl::OtherSpeakerScale),
            0.25
        );
        assert_eq!(t.GetSpeakingVolume.unwrap()(), 7);
        t.EndVoiceTweakMode.unwrap()();
    }
    assert_eq!(STARTED.load(Ordering::SeqCst), 1);
    assert_eq!(ENDED.load(Ordering::SeqCst), 1);
}
