//! Size/offset smoke-тесты порта `cdll_int.h`.
//! Ожидаемые числа посчитаны из C-layout (`repr(C)` = C-правила
//! выравнивания/паддинга); pointer-зависимые — через
//! `size_of::<usize>()`, остальные — абсолютные.

use std::mem::{offset_of, size_of, align_of};
use w1_b036::*;

const PTR: usize = size_of::<usize>();

#[test]
fn constants() {
    assert_eq!(MAX_ALIAS_NAME, 32);
    assert_eq!(SCRINFO_SCREENFLASH, 1);
    assert_eq!(SCRINFO_STRETCHED, 2);
    assert_eq!(CLDLL_INTERFACE_VERSION, 7);
}

#[test]
fn scalar_typedefs() {
    assert_eq!(size_of::<HSPRITE>(), 4);
    assert_eq!(size_of::<byte>(), 1);
    assert_eq!(size_of::<qboolean>(), 4);
    assert_eq!(size_of::<vec3_t>(), 12);
    assert_eq!(size_of::<Vec3>(), 12);
    assert_eq!(align_of::<vec3_t>(), 4);
}

#[test]
fn wrect() {
    assert_eq!(size_of::<wrect_t>(), 16);
    assert_eq!(offset_of!(wrect_t, left), 0);
    assert_eq!(offset_of!(wrect_t, right), 4);
    assert_eq!(offset_of!(wrect_t, top), 8);
    assert_eq!(offset_of!(wrect_t, bottom), 12);
}

#[test]
fn cmdalias() {
    // next ptr, name[32], value ptr
    assert_eq!(offset_of!(cmdalias_t, next), 0);
    assert_eq!(offset_of!(cmdalias_t, name), PTR);
    let value_off = (PTR + 32 + PTR - 1) / PTR * PTR;
    assert_eq!(offset_of!(cmdalias_t, value), value_off);
    assert_eq!(size_of::<cmdalias_t>(), value_off + PTR);
    #[cfg(target_pointer_width = "64")]
    assert_eq!(size_of::<cmdalias_t>(), 48);
    let d = cmdalias_t::default();
    assert!(d.next.is_null() && d.value.is_null());
}

#[test]
fn screeninfo() {
    // 5 * i32 + 256 * i16 = 20 + 512, align 4 (pointer-independent)
    assert_eq!(size_of::<SCREENINFO>(), 532);
    assert_eq!(align_of::<SCREENINFO>(), 4);
    assert_eq!(offset_of!(SCREENINFO, iSize), 0);
    assert_eq!(offset_of!(SCREENINFO, iCharHeight), 16);
    assert_eq!(offset_of!(SCREENINFO, charWidths), 20);
}

#[test]
fn client_data() {
    // origin[12] + viewangles[12] + iWeaponBits + fov = 32
    assert_eq!(size_of::<client_data_t>(), 32);
    assert_eq!(offset_of!(client_data_t, origin), 0);
    assert_eq!(offset_of!(client_data_t, viewangles), 12);
    assert_eq!(offset_of!(client_data_t, iWeaponBits), 24);
    assert_eq!(offset_of!(client_data_t, fov), 28);
}

#[test]
fn client_sprite() {
    // szName[64] + szSprite[64] + hspr + iRes + rc(16) = 152
    assert_eq!(size_of::<client_sprite_t>(), 152);
    assert_eq!(offset_of!(client_sprite_t, szName), 0);
    assert_eq!(offset_of!(client_sprite_t, szSprite), 64);
    assert_eq!(offset_of!(client_sprite_t, hspr), 128);
    assert_eq!(offset_of!(client_sprite_t, iRes), 132);
    assert_eq!(offset_of!(client_sprite_t, rc), 136);
}

#[test]
fn client_textmessage() {
    // effect(4) + 8 bytes + 6*f32(24) = 36, затем выравнивание под указатель
    assert_eq!(offset_of!(client_textmessage_t, effect), 0);
    assert_eq!(offset_of!(client_textmessage_t, r1), 4);
    assert_eq!(offset_of!(client_textmessage_t, a2), 11);
    assert_eq!(offset_of!(client_textmessage_t, x), 12);
    assert_eq!(offset_of!(client_textmessage_t, fxtime), 32);
    let pname_off = (36 + PTR - 1) / PTR * PTR;
    assert_eq!(offset_of!(client_textmessage_t, pName), pname_off);
    assert_eq!(offset_of!(client_textmessage_t, pMessage), pname_off + PTR);
    assert_eq!(size_of::<client_textmessage_t>(), pname_off + 2 * PTR);
    #[cfg(target_pointer_width = "64")]
    assert_eq!(size_of::<client_textmessage_t>(), 56);
}

#[test]
fn hud_player_info() {
    assert_eq!(offset_of!(hud_player_info_t, name), 0);
    assert_eq!(offset_of!(hud_player_info_t, ping), PTR);
    assert_eq!(offset_of!(hud_player_info_t, thisplayer), PTR + 2);
    assert_eq!(offset_of!(hud_player_info_t, spectator), PTR + 3);
    assert_eq!(offset_of!(hud_player_info_t, packetloss), PTR + 4);
    #[cfg(target_pointer_width = "64")]
    {
        // model@16 topcolor@24 bottomcolor@26 padding m_nSteamID@32 size 40
        assert_eq!(offset_of!(hud_player_info_t, model), 16);
        assert_eq!(offset_of!(hud_player_info_t, topcolor), 24);
        assert_eq!(offset_of!(hud_player_info_t, bottomcolor), 26);
        assert_eq!(offset_of!(hud_player_info_t, m_nSteamID), 32);
        assert_eq!(size_of::<hud_player_info_t>(), 40);
    }
    let d = hud_player_info_t::default();
    assert!(d.name.is_null() && d.model.is_null() && d.m_nSteamID == 0);
}

#[test]
fn enginefuncs_layout() {
    // 134 поля, все — размер указателя (128 Option<fn> + 6 сырых указателей под-API)
    assert_eq!(size_of::<cl_enginefunc_t>(), 134 * PTR);
    assert_eq!(align_of::<cl_enginefunc_t>(), PTR);
    assert_eq!(offset_of!(cl_enginefunc_t, pfnSPR_Load), 0);
    assert_eq!(offset_of!(cl_enginefunc_t, pfnSPR_GetList), 10 * PTR);
    assert_eq!(offset_of!(cl_enginefunc_t, Con_Printf), 40 * PTR);
    assert_eq!(offset_of!(cl_enginefunc_t, COM_FreeFile), 81 * PTR);
    // под-API начинаются с 83-го поля (index 82)
    assert_eq!(offset_of!(cl_enginefunc_t, pTriAPI), 82 * PTR);
    assert_eq!(offset_of!(cl_enginefunc_t, pEfxAPI), 83 * PTR);
    assert_eq!(offset_of!(cl_enginefunc_t, pEventAPI), 84 * PTR);
    assert_eq!(offset_of!(cl_enginefunc_t, pDemoAPI), 85 * PTR);
    assert_eq!(offset_of!(cl_enginefunc_t, pNetAPI), 86 * PTR);
    assert_eq!(offset_of!(cl_enginefunc_t, pVoiceTweak), 87 * PTR);
    assert_eq!(offset_of!(cl_enginefunc_t, IsSpectateOnly), 88 * PTR);
    assert_eq!(offset_of!(cl_enginefunc_t, GetPlayerUniqueID), 94 * PTR);
    assert_eq!(offset_of!(cl_enginefunc_t, pfnVguiWrap2_GetMouseDelta), 133 * PTR);
}

#[test]
fn enginefuncs_default_is_all_none_and_null() {
    let fns = cl_enginefunc_t::default();
    assert!(fns.pfnSPR_Load.is_none());
    assert!(fns.Con_Printf.is_none());
    assert!(fns.GetPlayerUniqueID.is_none());
    assert!(fns.pfnVguiWrap2_GetMouseDelta.is_none());
    assert!(fns.pTriAPI.is_null());
    assert!(fns.pNetAPI.is_null());
    assert!(fns.pVoiceTweak.is_null());
}

#[test]
fn opaque_stubs_are_zero_sized() {
    assert_eq!(size_of::<cl_entity_s>(), 0);
    assert_eq!(size_of::<model_s>(), 0);
    assert_eq!(size_of::<screenfade_s>(), 0);
    assert_eq!(size_of::<tagPOINT>(), 0);
    assert_eq!(size_of::<IVoiceTweak_s>(), 0);
}

#[test]
fn construct_small_structs() {
    let cd = client_data_t {
        origin: [1.0, 2.0, 3.0],
        viewangles: [0.0; 3],
        iWeaponBits: 0,
        fov: 90.0,
    };
    assert_eq!(cd.fov, 90.0);
    let info = hud_player_info_t {
        m_nSteamID: 7656_1198_0000_0000,
        ..Default::default()
    };
    assert_eq!(info.m_nSteamID, 7656_1198_0000_0000);
}
