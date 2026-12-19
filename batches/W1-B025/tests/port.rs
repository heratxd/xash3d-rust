use std::mem::{align_of, offset_of, size_of};
use std::os::raw::{c_float, c_int};
use std::sync::atomic::{AtomicI32, Ordering};
use w1_b025::{
    efx_api_t, particle_s, pmtrace_s, Vec3, TEMPENTITY, TENTPRIORITY_HIGH, TENTPRIORITY_LOW,
    FTENT_CLIENTCUSTOM, FTENT_COLLIDEALL, FTENT_COLLIDEKILL, FTENT_COLLIDEWORLD, FTENT_FADEOUT,
    FTENT_FLICKER, FTENT_GRAVITY, FTENT_HITSOUND, FTENT_NONE, FTENT_NOMODEL, FTENT_PERSIST,
    FTENT_PLYRATTACHMENT, FTENT_ROTATE, FTENT_SCALE, FTENT_SINEWAVE, FTENT_SLOWGRAVITY,
    FTENT_SMOKETRAIL, FTENT_SPARKSHOWER, FTENT_SPIRAL, FTENT_SPRANIMATE, FTENT_SPRANIMATELOOP,
    FTENT_SPRCYCLE,
};

#[test]
fn const_spot_values() {
    assert_eq!(TENTPRIORITY_LOW, 0);
    assert_eq!(TENTPRIORITY_HIGH, 1);
    assert_eq!(FTENT_NONE, 0x0000_0000);
    assert_eq!(FTENT_SINEWAVE, 0x0000_0001);
    assert_eq!(FTENT_GRAVITY, 0x0000_0002);
    assert_eq!(FTENT_ROTATE, 0x0000_0004);
    assert_eq!(FTENT_SLOWGRAVITY, 0x0000_0008);
    assert_eq!(FTENT_SMOKETRAIL, 0x0000_0010);
    assert_eq!(FTENT_COLLIDEWORLD, 0x0000_0020);
    assert_eq!(FTENT_FLICKER, 0x0000_0040);
    assert_eq!(FTENT_FADEOUT, 0x0000_0080);
    assert_eq!(FTENT_SPRANIMATE, 0x0000_0100);
    assert_eq!(FTENT_HITSOUND, 0x0000_0200);
    assert_eq!(FTENT_SPIRAL, 0x0000_0400);
    assert_eq!(FTENT_SPRCYCLE, 0x0000_0800);
    assert_eq!(FTENT_COLLIDEALL, 0x0000_1000);
    assert_eq!(FTENT_PERSIST, 0x0000_2000);
    assert_eq!(FTENT_COLLIDEKILL, 0x0000_4000);
    assert_eq!(FTENT_PLYRATTACHMENT, 0x0000_8000);
    assert_eq!(FTENT_SPRANIMATELOOP, 0x0001_0000);
    assert_eq!(FTENT_SPARKSHOWER, 0x0002_0000);
    assert_eq!(FTENT_NOMODEL, 0x0004_0000);
    assert_eq!(FTENT_CLIENTCUSTOM, 0x0008_0000);
    assert_eq!(FTENT_SCALE, 0x0010_0000);
    // flags — последовательные степени двойки (кроме FTENT_NONE)
    let flags = [
        FTENT_SINEWAVE,
        FTENT_GRAVITY,
        FTENT_ROTATE,
        FTENT_SLOWGRAVITY,
        FTENT_SMOKETRAIL,
        FTENT_COLLIDEWORLD,
        FTENT_FLICKER,
        FTENT_FADEOUT,
        FTENT_SPRANIMATE,
        FTENT_HITSOUND,
        FTENT_SPIRAL,
        FTENT_SPRCYCLE,
        FTENT_COLLIDEALL,
        FTENT_PERSIST,
        FTENT_COLLIDEKILL,
        FTENT_PLYRATTACHMENT,
        FTENT_SPRANIMATELOOP,
        FTENT_SPARKSHOWER,
        FTENT_NOMODEL,
        FTENT_CLIENTCUSTOM,
        FTENT_SCALE,
    ];
    for (i, &f) in flags.iter().enumerate() {
        assert_eq!(f, 1 << i, "flag #{i}");
        assert_eq!(f.count_ones(), 1);
    }
}

#[cfg(target_pointer_width = "64")]
#[test]
fn layout_tempentity_64() {
    // offsets до entity совпадают с C; entity — zero-size dedup-заглушка,
    // поэтому size (88) меньше полного C TEMPENTITY.
    assert_eq!(offset_of!(TEMPENTITY, flags), 0);
    assert_eq!(offset_of!(TEMPENTITY, die), 4);
    assert_eq!(offset_of!(TEMPENTITY, frameMax), 8);
    assert_eq!(offset_of!(TEMPENTITY, x), 12);
    assert_eq!(offset_of!(TEMPENTITY, y), 16);
    assert_eq!(offset_of!(TEMPENTITY, z), 20);
    assert_eq!(offset_of!(TEMPENTITY, fadeSpeed), 24);
    assert_eq!(offset_of!(TEMPENTITY, bounceFactor), 28);
    assert_eq!(offset_of!(TEMPENTITY, hitSound), 32);
    assert_eq!(offset_of!(TEMPENTITY, hitcallback), 40);
    assert_eq!(offset_of!(TEMPENTITY, callback), 48);
    assert_eq!(offset_of!(TEMPENTITY, next), 56);
    assert_eq!(offset_of!(TEMPENTITY, priority), 64);
    assert_eq!(offset_of!(TEMPENTITY, clientIndex), 68);
    assert_eq!(offset_of!(TEMPENTITY, tentOffset), 72);
    assert_eq!(offset_of!(TEMPENTITY, entity), 84);
    assert_eq!(size_of::<TEMPENTITY>(), 88);
    assert_eq!(align_of::<TEMPENTITY>(), 8);
}

#[cfg(target_pointer_width = "64")]
#[test]
fn layout_efx_api_64() {
    // 74 function-pointer поля * 8 байт
    assert_eq!(size_of::<efx_api_t>(), 74 * 8);
    assert_eq!(size_of::<efx_api_t>(), 592);
    assert_eq!(align_of::<efx_api_t>(), 8);
    assert_eq!(offset_of!(efx_api_t, R_AllocParticle), 0);
    assert_eq!(offset_of!(efx_api_t, R_BlobExplosion), 8);
    assert_eq!(offset_of!(efx_api_t, R_Blood), 16);
    assert_eq!(offset_of!(efx_api_t, R_Projectile), 26 * 8);
    assert_eq!(offset_of!(efx_api_t, Draw_DecalIndex), 51 * 8);
    assert_eq!(offset_of!(efx_api_t, R_BeamCirclePoints), 56 * 8);
    assert_eq!(offset_of!(efx_api_t, CL_AllocDlight), 64 * 8);
    assert_eq!(offset_of!(efx_api_t, CL_TentEntAllocCustom), 69 * 8);
    assert_eq!(offset_of!(efx_api_t, R_FireCustomDecal), 73 * 8);
    assert_eq!(size_of::<Option<unsafe extern "C" fn()>>(), 8);
}

#[test]
fn vec3_layout_and_conversions() {
    assert_eq!(size_of::<Vec3>(), 12);
    assert_eq!(align_of::<Vec3>(), 4);
    let v = Vec3::new(1.0, 2.0, 3.0);
    assert_eq!(<[f32; 3]>::from(v), [1.0, 2.0, 3.0]);
    assert_eq!(Vec3::from([4.0, 5.0, 6.0]), Vec3::new(4.0, 5.0, 6.0));
    assert_eq!(Vec3::default(), Vec3::new(0.0, 0.0, 0.0));
}

#[test]
fn tempentity_default_smoke() {
    let t = TEMPENTITY::default();
    assert_eq!(t.flags, 0);
    assert_eq!(t.die, 0.0);
    assert_eq!(t.frameMax, 0.0);
    assert_eq!((t.x, t.y, t.z), (0.0, 0.0, 0.0));
    assert_eq!(t.fadeSpeed, 0.0);
    assert_eq!(t.bounceFactor, 0.0);
    assert_eq!(t.hitSound, 0);
    assert!(t.hitcallback.is_none());
    assert!(t.callback.is_none());
    assert!(t.next.is_null());
    assert_eq!(t.priority, TENTPRIORITY_LOW);
    assert_eq!(t.clientIndex, 0);
    assert_eq!(t.tentOffset, Vec3::default());
}

#[test]
fn efx_api_default_all_none_spot() {
    let api = efx_api_t::default();
    assert!(api.R_AllocParticle.is_none());
    assert!(api.R_BlobExplosion.is_none());
    assert!(api.R_Projectile.is_none());
    assert!(api.R_TracerParticles.is_none());
    assert!(api.R_TempSprite.is_none());
    assert!(api.Draw_DecalIndexFromName.is_none());
    assert!(api.R_BeamEnts.is_none());
    assert!(api.CL_AllocDlight.is_none());
    assert!(api.CL_TentEntAllocCustom.is_none());
    assert!(api.R_LookupColor.is_none());
    assert!(api.R_FireCustomDecal.is_none());
}

static BLOB_CALLS: AtomicI32 = AtomicI32::new(0);
static BLOB_SUM: AtomicI32 = AtomicI32::new(0);

unsafe extern "C" fn fake_blob(org: *mut c_float) {
    // SAFETY (test): caller passes valid [f32; 3].
    let s = unsafe { (*org) + (*org.add(1)) + (*org.add(2)) };
    BLOB_CALLS.fetch_add(1, Ordering::SeqCst);
    BLOB_SUM.store(s as c_int, Ordering::SeqCst);
}

static HIT_CALLS: AtomicI32 = AtomicI32::new(0);

unsafe extern "C" fn fake_hit(_ent: *mut TEMPENTITY, _ptr: *mut pmtrace_s) {
    HIT_CALLS.fetch_add(1, Ordering::SeqCst);
}

unsafe extern "C" fn fake_particle_cb(_p: *mut particle_s, _ft: c_float) {}

static ALLOC_CB_SEEN: AtomicI32 = AtomicI32::new(0);

unsafe extern "C" fn fake_alloc(
    cb: Option<unsafe extern "C" fn(*mut particle_s, c_float)>,
) -> *mut particle_s {
    if cb.is_some() {
        ALLOC_CB_SEEN.store(1, Ordering::SeqCst);
    }
    std::ptr::null_mut()
}

#[test]
fn assign_and_call_callbacks() {
    let mut api = efx_api_t::default();
    api.R_BlobExplosion = Some(fake_blob);
    api.R_AllocParticle = Some(fake_alloc);

    let mut org = [1.0f32, 2.0, 3.0];
    // SAFETY (test): fake_blob reads 3 floats from org; pointers valid for call.
    unsafe { api.R_BlobExplosion.unwrap()(org.as_mut_ptr()) };
    assert_eq!(BLOB_CALLS.load(Ordering::SeqCst), 1);
    assert_eq!(BLOB_SUM.load(Ordering::SeqCst), 6);

    // SAFETY (test): fake_alloc only checks Some.
    let p = unsafe { api.R_AllocParticle.unwrap()(Some(fake_particle_cb)) };
    assert!(p.is_null());
    assert_eq!(ALLOC_CB_SEEN.load(Ordering::SeqCst), 1);

    // TEMPENTITY callbacks
    let mut t = TEMPENTITY::default();
    t.flags = FTENT_CLIENTCUSTOM | FTENT_GRAVITY;
    t.priority = TENTPRIORITY_HIGH;
    t.clientIndex = 3;
    t.tentOffset = Vec3::new(0.0, 0.0, 16.0);
    t.hitcallback = Some(fake_hit);
    // SAFETY (test): fake_hit touches no pointers.
    unsafe { t.hitcallback.unwrap()(&mut t, std::ptr::null_mut()) };
    assert_eq!(HIT_CALLS.load(Ordering::SeqCst), 1);
    assert_eq!(t.flags & FTENT_CLIENTCUSTOM, FTENT_CLIENTCUSTOM);
    assert_eq!(t.tentOffset.z, 16.0);
}
