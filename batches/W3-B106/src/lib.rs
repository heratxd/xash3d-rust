//! Порт `xash3d/loader/wine/mmreg.h` (249 строк) — Wine/MPlayer multimedia
//! registry: WAVE-фильтры ACM, `WAVEFORMATEX`, `WAVEFORMATEXTENSIBLE`,
//! `MPEGLAYER3WAVEFORMAT`, `GUID` и все `WAVE_FORMAT_*` wFormatTag ID.
//!
//! Раскладка — в точности как в C:
//! - `WAVEFILTER`, `WAVEFILTER_VOLUME`, `WAVEFILTER_ECHO`, `WAVEFORMATEX`
//!   объявлены в C с `__attribute__((__packed__))` → `#[repr(C, packed)]`
//!   (в частности `WAVEFORMATEX` = 18 байт: 2+2+4+4+2+2+2, без хвостового паддинга);
//! - `MPEGLAYER3WAVEFORMAT` — `WINE_PACKED` → тоже `#[repr(C, packed)]` (30 байт);
//! - `GUID` и `WAVEFORMATEXTENSIBLE` — обычные `#[repr(C)]` (16 и 40 байт):
//!   у extensible `Format` (18, align 1) + `Samples` (2) → `dwChannelMask`
//!   ровно на смещении 20, `SubFormat` на 24;
//! - `GUID.f1` в C — `unsigned long`; в Win32 ABI (`windef.h`) это 32 бита,
//!   поэтому здесь `ULONG = u32` (dedup), а не нативный 64-битный `u64` LP64.
//!
//! Заголовочные guard-макросы (`ACM_WAVEFILTER`, `_WAVEFORMATEX_`, …) и
//! вендорные комментарии к `WAVE_FORMAT_*` (сохранены построчно справа)
//! смысла в Rust не имеют / оставлены только как комментарий.

#![allow(non_camel_case_types, non_snake_case)]

// ---- dedup: типы из windef.h ----------------------------------------------
// dedup: `WORD` из `windef.h` (`unsigned short`).
pub type WORD = u16;
// dedup: `DWORD` из `windef.h` (`unsigned long` в Win32 ABI = 32 бита).
pub type DWORD = u32;
// dedup: `ULONG` из `windef.h` — в Win32 ABI 32 бита (см. `GUID.f1` ниже).
pub type ULONG = u32;

// ---- константы ACM WAVEFILTER (mmreg.h:21-22, 33, 42) ----------------------
pub const WAVE_FILTER_UNKNOWN: WORD = 0x0000;
pub const WAVE_FILTER_DEVELOPMENT: WORD = 0xFFFF;
pub const WAVE_FILTER_VOLUME: WORD = 0x0001;
pub const WAVE_FILTER_ECHO: WORD = 0x0002;

// ---- WAVEFILTER -------------------------------------------------------------
/// C: `typedef struct __attribute__((__packed__)) WAVEFILTER { ... }`.
#[repr(C, packed)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WAVEFILTER {
    pub cbStruct: DWORD,
    pub dwFilterTag: DWORD,
    pub fdwFilter: DWORD,
    pub dwReserved: [DWORD; 5],
}
pub type PWAVEFILTER = *mut WAVEFILTER;
pub type NPWAVEFILTER = *mut WAVEFILTER;
pub type LPWAVEFILTER = *mut WAVEFILTER;

/// C: `typedef struct __attribute__((__packed__)) WAVEFILTER_VOLUME { ... } VOLUMEWAVEFILTER`.
#[repr(C, packed)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WAVEFILTER_VOLUME {
    pub wfltr: WAVEFILTER,
    pub dwVolume: DWORD,
}
/// C-alias: typedef-имя той же структуры.
pub type VOLUMEWAVEFILTER = WAVEFILTER_VOLUME;
pub type PVOLUMEWAVEFILTER = *mut WAVEFILTER_VOLUME;
pub type NPVOLUMEWAVEFILTER = *mut WAVEFILTER_VOLUME;
pub type LPVOLUMEWAVEFILTER = *mut WAVEFILTER_VOLUME;

/// C: `typedef struct __attribute__((__packed__)) WAVEFILTER_ECHO { ... } ECHOWAVEFILTER`.
#[repr(C, packed)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WAVEFILTER_ECHO {
    pub wfltr: WAVEFILTER,
    pub dwVolume: DWORD,
    pub dwDelay: DWORD,
}
/// C-alias: typedef-имя той же структуры.
pub type ECHOWAVEFILTER = WAVEFILTER_ECHO;
pub type PECHOWAVEFILTER = *mut WAVEFILTER_ECHO;
pub type NPECHOWAVEFILTER = *mut WAVEFILTER_ECHO;
pub type LPECHOWAVEFILTER = *mut WAVEFILTER_ECHO;

// ---- WAVEFORMATEX -----------------------------------------------------------
/// C: `typedef struct __attribute__((__packed__)) WAVEFORMATEX { ... }`
/// (18 байт, align 1).
#[repr(C, packed)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WAVEFORMATEX {
    pub wFormatTag: WORD,
    pub nChannels: WORD,
    pub nSamplesPerSec: DWORD,
    pub nAvgBytesPerSec: DWORD,
    pub nBlockAlign: WORD,
    pub wBitsPerSample: WORD,
    pub cbSize: WORD,
}
pub type PWAVEFORMATEX = *mut WAVEFORMATEX;
pub type NPWAVEFORMATEX = *mut WAVEFORMATEX;
pub type LPWAVEFORMATEX = *mut WAVEFORMATEX;

// ---- GUID -------------------------------------------------------------------
/// C: `typedef struct { unsigned long f1; unsigned short f2; unsigned short f3; unsigned char f4[8]; } GUID;`
/// `f1: ULONG` (= u32 в Win32 ABI) — иначе на LP64 размер уехал бы с 16 на 24 байта.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GUID {
    pub f1: ULONG,
    pub f2: WORD,
    pub f3: WORD,
    pub f4: [u8; 8],
}

// ---- WAVEFORMATEXTENSIBLE ---------------------------------------------------
/// C (вложенный union `Samples`): три имени одного и того же `WORD`.
/// В Rust union — чтение полей `unsafe`; удобные обёртки — методы
/// [`WAVEFORMATEXTENSIBLE::w_valid_bits_per_sample`] и т.п.
#[repr(C)]
#[derive(Clone, Copy)]
pub union WAVEFORMATEXTENSIBLE_Samples {
    pub wValidBitsPerSample: WORD,
    pub wSamplesPerBlock: WORD,
    pub wReserved: WORD,
}
// Debug/PartialEq/Eq для union вручную (derive для union не генерируется):
// все варианты — один и тот же WORD, сравниваем/печатаем его значение.
impl std::fmt::Debug for WAVEFORMATEXTENSIBLE_Samples {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // SAFETY: чтение любого варианта того же WORD безопасно.
        let v = unsafe { self.wReserved };
        f.debug_struct("WAVEFORMATEXTENSIBLE_Samples")
            .field("wValidBitsPerSample", &v)
            .field("wSamplesPerBlock", &v)
            .field("wReserved", &v)
            .finish()
    }
}
impl PartialEq for WAVEFORMATEXTENSIBLE_Samples {
    fn eq(&self, other: &Self) -> bool {
        // SAFETY: см. Debug выше.
        unsafe { self.wReserved == other.wReserved }
    }
}
impl Eq for WAVEFORMATEXTENSIBLE_Samples {}
impl Default for WAVEFORMATEXTENSIBLE_Samples {
    fn default() -> Self {
        Self { wReserved: 0 }
    }
}
impl WAVEFORMATEXTENSIBLE_Samples {
    pub const fn new(value: WORD) -> Self {
        Self { wReserved: value }
    }
}

/// C: `typedef struct { WAVEFORMATEX Format; union {...} Samples; DWORD dwChannelMask; GUID SubFormat; } WAVEFORMATEXTENSIBLE`
/// (40 байт: Format 0..18, Samples 18..20, dwChannelMask 20..24, SubFormat 24..40).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WAVEFORMATEXTENSIBLE {
    pub Format: WAVEFORMATEX,
    pub Samples: WAVEFORMATEXTENSIBLE_Samples,
    pub dwChannelMask: DWORD,
    pub SubFormat: GUID,
}
pub type PWAVEFORMATEXTENSIBLE = *mut WAVEFORMATEXTENSIBLE;

impl WAVEFORMATEXTENSIBLE {
    /// `Samples.wValidBitsPerSample` (bits of precision).
    pub fn w_valid_bits_per_sample(&self) -> WORD {
        // SAFETY: все варианты union — один WORD в той же памяти.
        unsafe { self.Samples.wValidBitsPerSample }
    }
    /// `Samples.wSamplesPerBlock` (valid if wBitsPerSample==0).
    pub fn w_samples_per_block(&self) -> WORD {
        // SAFETY: см. w_valid_bits_per_sample.
        unsafe { self.Samples.wSamplesPerBlock }
    }
    /// `Samples.wReserved` (if neither applies, set to zero).
    pub fn w_reserved(&self) -> WORD {
        // SAFETY: см. w_valid_bits_per_sample.
        unsafe { self.Samples.wReserved }
    }
    pub fn set_w_valid_bits_per_sample(&mut self, v: WORD) {
        self.Samples = WAVEFORMATEXTENSIBLE_Samples { wValidBitsPerSample: v };
    }
    pub fn set_w_samples_per_block(&mut self, v: WORD) {
        self.Samples = WAVEFORMATEXTENSIBLE_Samples { wSamplesPerBlock: v };
    }
    pub fn set_w_reserved(&mut self, v: WORD) {
        self.Samples = WAVEFORMATEXTENSIBLE_Samples { wReserved: v };
    }
}

// ---- MPEGLAYER3WAVEFORMAT ---------------------------------------------------
/// C: `typedef struct WINE_PACKED mpeglayer3waveformat_tag { ... } MPEGLAYER3WAVEFORMAT`
/// (поля WAVEFORMATEX + wID/fdwFlags/nBlockSize/nFramesPerBlock/nCodecDelay; 30 байт).
#[repr(C, packed)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MPEGLAYER3WAVEFORMAT {
    pub wFormatTag: WORD,
    pub nChannels: WORD,
    pub nSamplesPerSec: DWORD,
    pub nAvgBytesPerSec: DWORD,
    pub nBlockAlign: WORD,
    pub wBitsPerSample: WORD,
    pub cbSize: WORD,
    pub wID: WORD,
    pub fdwFlags: DWORD,
    pub nBlockSize: WORD,
    pub nFramesPerBlock: WORD,
    pub nCodecDelay: WORD,
}

// ---- WAVE form wFormatTag IDs (mmreg.h:110-246) -----------------------------
pub const WAVE_FORMAT_UNKNOWN: WORD = 0x0000; // Microsoft Corporation
pub const WAVE_FORMAT_ADPCM: WORD = 0x0002; // Microsoft Corporation
pub const WAVE_FORMAT_IEEE_FLOAT: WORD = 0x0003; // Microsoft Corporation
pub const WAVE_FORMAT_VSELP: WORD = 0x0004; // Compaq Computer Corp.
pub const WAVE_FORMAT_IBM_CVSD: WORD = 0x0005; // IBM Corporation
pub const WAVE_FORMAT_ALAW: WORD = 0x0006; // Microsoft Corporation
pub const WAVE_FORMAT_MULAW: WORD = 0x0007; // Microsoft Corporation
pub const WAVE_FORMAT_DTS: WORD = 0x0008; // Microsoft Corporation
pub const WAVE_FORMAT_OKI_ADPCM: WORD = 0x0010; // OKI
pub const WAVE_FORMAT_DVI_ADPCM: WORD = 0x0011; // Intel Corporation
pub const WAVE_FORMAT_IMA_ADPCM: WORD = WAVE_FORMAT_DVI_ADPCM; // Intel Corporation
pub const WAVE_FORMAT_MEDIASPACE_ADPCM: WORD = 0x0012; // Videologic
pub const WAVE_FORMAT_SIERRA_ADPCM: WORD = 0x0013; // Sierra Semiconductor Corp
pub const WAVE_FORMAT_G723_ADPCM: WORD = 0x0014; // Antex Electronics Corporation
pub const WAVE_FORMAT_DIGISTD: WORD = 0x0015; // DSP Solutions, Inc.
pub const WAVE_FORMAT_DIGIFIX: WORD = 0x0016; // DSP Solutions, Inc.
pub const WAVE_FORMAT_DIALOGIC_OKI_ADPCM: WORD = 0x0017; // Dialogic Corporation
pub const WAVE_FORMAT_MEDIAVISION_ADPCM: WORD = 0x0018; // Media Vision, Inc.
pub const WAVE_FORMAT_CU_CODEC: WORD = 0x0019; // Hewlett-Packard Company
pub const WAVE_FORMAT_YAMAHA_ADPCM: WORD = 0x0020; // Yamaha Corporation of America
pub const WAVE_FORMAT_SONARC: WORD = 0x0021; // Speech Compression
pub const WAVE_FORMAT_DSPGROUP_TRUESPEECH: WORD = 0x0022; // DSP Group, Inc
pub const WAVE_FORMAT_ECHOSC1: WORD = 0x0023; // Echo Speech Corporation
pub const WAVE_FORMAT_AUDIOFILE_AF36: WORD = 0x0024; // Virtual Music, Inc.
pub const WAVE_FORMAT_APTX: WORD = 0x0025; // Audio Processing Technology
pub const WAVE_FORMAT_AUDIOFILE_AF10: WORD = 0x0026; // Virtual Music, Inc.
pub const WAVE_FORMAT_PROSODY_1612: WORD = 0x0027; // Aculab plc
pub const WAVE_FORMAT_LRC: WORD = 0x0028; // Merging Technologies S.A.
pub const WAVE_FORMAT_DOLBY_AC2: WORD = 0x0030; // Dolby Laboratories
pub const WAVE_FORMAT_GSM610: WORD = 0x0031; // Microsoft Corporation
pub const WAVE_FORMAT_MSNAUDIO: WORD = 0x0032; // Microsoft Corporation
pub const WAVE_FORMAT_ANTEX_ADPCME: WORD = 0x0033; // Antex Electronics Corporation
pub const WAVE_FORMAT_CONTROL_RES_VQLPC: WORD = 0x0034; // Control Resources Limited
pub const WAVE_FORMAT_DIGIREAL: WORD = 0x0035; // DSP Solutions, Inc.
pub const WAVE_FORMAT_DIGIADPCM: WORD = 0x0036; // DSP Solutions, Inc.
pub const WAVE_FORMAT_CONTROL_RES_CR10: WORD = 0x0037; // Control Resources Limited
pub const WAVE_FORMAT_NMS_VBXADPCM: WORD = 0x0038; // Natural MicroSystems
pub const WAVE_FORMAT_CS_IMAADPCM: WORD = 0x0039; // Crystal Semiconductor IMA ADPCM
pub const WAVE_FORMAT_ECHOSC3: WORD = 0x003A; // Echo Speech Corporation
pub const WAVE_FORMAT_ROCKWELL_ADPCM: WORD = 0x003B; // Rockwell International
pub const WAVE_FORMAT_ROCKWELL_DIGITALK: WORD = 0x003C; // Rockwell International
pub const WAVE_FORMAT_XEBEC: WORD = 0x003D; // Xebec Multimedia Solutions Limited
pub const WAVE_FORMAT_G721_ADPCM: WORD = 0x0040; // Antex Electronics Corporation
pub const WAVE_FORMAT_G728_CELP: WORD = 0x0041; // Antex Electronics Corporation
pub const WAVE_FORMAT_MSG723: WORD = 0x0042; // Microsoft Corporation
pub const WAVE_FORMAT_MPEG: WORD = 0x0050; // Microsoft Corporation
pub const WAVE_FORMAT_RT24: WORD = 0x0052; // InSoft, Inc.
pub const WAVE_FORMAT_PAC: WORD = 0x0053; // InSoft, Inc.
pub const WAVE_FORMAT_MPEGLAYER3: WORD = 0x0055; // ISO/MPEG Layer3 Format Tag
pub const WAVE_FORMAT_LUCENT_G723: WORD = 0x0059; // Lucent Technologies
pub const WAVE_FORMAT_CIRRUS: WORD = 0x0060; // Cirrus Logic
pub const WAVE_FORMAT_ESPCM: WORD = 0x0061; // ESS Technology
pub const WAVE_FORMAT_VOXWARE: WORD = 0x0062; // Voxware Inc
pub const WAVE_FORMAT_CANOPUS_ATRAC: WORD = 0x0063; // Canopus, co., Ltd.
pub const WAVE_FORMAT_G726_ADPCM: WORD = 0x0064; // APICOM
pub const WAVE_FORMAT_G722_ADPCM: WORD = 0x0065; // APICOM
pub const WAVE_FORMAT_DSAT_DISPLAY: WORD = 0x0067; // Microsoft Corporation
pub const WAVE_FORMAT_VOXWARE_BYTE_ALIGNED: WORD = 0x0069; // Voxware Inc
pub const WAVE_FORMAT_VOXWARE_AC8: WORD = 0x0070; // Voxware Inc
pub const WAVE_FORMAT_VOXWARE_AC10: WORD = 0x0071; // Voxware Inc
pub const WAVE_FORMAT_VOXWARE_AC16: WORD = 0x0072; // Voxware Inc
pub const WAVE_FORMAT_VOXWARE_AC20: WORD = 0x0073; // Voxware Inc
pub const WAVE_FORMAT_VOXWARE_RT24: WORD = 0x0074; // Voxware Inc
pub const WAVE_FORMAT_VOXWARE_RT29: WORD = 0x0075; // Voxware Inc
pub const WAVE_FORMAT_VOXWARE_RT29HW: WORD = 0x0076; // Voxware Inc
pub const WAVE_FORMAT_VOXWARE_VR12: WORD = 0x0077; // Voxware Inc
pub const WAVE_FORMAT_VOXWARE_VR18: WORD = 0x0078; // Voxware Inc
pub const WAVE_FORMAT_VOXWARE_TQ40: WORD = 0x0079; // Voxware Inc
pub const WAVE_FORMAT_SOFTSOUND: WORD = 0x0080; // Softsound, Ltd.
pub const WAVE_FORMAT_VOXWARE_TQ60: WORD = 0x0081; // Voxware Inc
pub const WAVE_FORMAT_MSRT24: WORD = 0x0082; // Microsoft Corporation
pub const WAVE_FORMAT_G729A: WORD = 0x0083; // AT&T Labs, Inc.
pub const WAVE_FORMAT_MVI_MVI2: WORD = 0x0084; // Motion Pixels
pub const WAVE_FORMAT_DF_G726: WORD = 0x0085; // DataFusion Systems (Pty) (Ltd)
pub const WAVE_FORMAT_DF_GSM610: WORD = 0x0086; // DataFusion Systems (Pty) (Ltd)
pub const WAVE_FORMAT_ISIAUDIO: WORD = 0x0088; // Iterated Systems, Inc.
pub const WAVE_FORMAT_ONLIVE: WORD = 0x0089; // OnLive! Technologies, Inc.
pub const WAVE_FORMAT_SBC24: WORD = 0x0091; // Siemens Business Communications Sys
pub const WAVE_FORMAT_DOLBY_AC3_SPDIF: WORD = 0x0092; // Sonic Foundry
pub const WAVE_FORMAT_MEDIASONIC_G723: WORD = 0x0093; // MediaSonic
pub const WAVE_FORMAT_PROSODY_8KBPS: WORD = 0x0094; // Aculab plc
pub const WAVE_FORMAT_ZYXEL_ADPCM: WORD = 0x0097; // ZyXEL Communications, Inc.
pub const WAVE_FORMAT_PHILIPS_LPCBB: WORD = 0x0098; // Philips Speech Processing
pub const WAVE_FORMAT_PACKED: WORD = 0x0099; // Studer Professional Audio AG
pub const WAVE_FORMAT_MALDEN_PHONYTALK: WORD = 0x00A0; // Malden Electronics Ltd.
pub const WAVE_FORMAT_RHETOREX_ADPCM: WORD = 0x0100; // Rhetorex Inc.
pub const WAVE_FORMAT_IRAT: WORD = 0x0101; // BeCubed Software Inc.
pub const WAVE_FORMAT_VIVO_G723: WORD = 0x0111; // Vivo Software
pub const WAVE_FORMAT_VIVO_SIREN: WORD = 0x0112; // Vivo Software
pub const WAVE_FORMAT_DIGITAL_G723: WORD = 0x0123; // Digital Equipment Corporation
pub const WAVE_FORMAT_SANYO_LD_ADPCM: WORD = 0x0125; // Sanyo Electric Co., Ltd.
pub const WAVE_FORMAT_SIPROLAB_ACEPLNET: WORD = 0x0130; // Sipro Lab Telecom Inc.
pub const WAVE_FORMAT_SIPROLAB_ACELP4800: WORD = 0x0131; // Sipro Lab Telecom Inc.
pub const WAVE_FORMAT_SIPROLAB_ACELP8V3: WORD = 0x0132; // Sipro Lab Telecom Inc.
pub const WAVE_FORMAT_SIPROLAB_G729: WORD = 0x0133; // Sipro Lab Telecom Inc.
pub const WAVE_FORMAT_SIPROLAB_G729A: WORD = 0x0134; // Sipro Lab Telecom Inc.
pub const WAVE_FORMAT_SIPROLAB_KELVIN: WORD = 0x0135; // Sipro Lab Telecom Inc.
pub const WAVE_FORMAT_G726ADPCM: WORD = 0x0140; // Dictaphone Corporation
pub const WAVE_FORMAT_QUALCOMM_PUREVOICE: WORD = 0x0150; // Qualcomm, Inc.
pub const WAVE_FORMAT_QUALCOMM_HALFRATE: WORD = 0x0151; // Qualcomm, Inc.
pub const WAVE_FORMAT_TUBGSM: WORD = 0x0155; // Ring Zero Systems, Inc.
pub const WAVE_FORMAT_MSAUDIO1: WORD = 0x0160; // Microsoft Corporation
pub const WAVE_FORMAT_CREATIVE_ADPCM: WORD = 0x0200; // Creative Labs, Inc
pub const WAVE_FORMAT_CREATIVE_FASTSPEECH8: WORD = 0x0202; // Creative Labs, Inc
pub const WAVE_FORMAT_CREATIVE_FASTSPEECH10: WORD = 0x0203; // Creative Labs, Inc
pub const WAVE_FORMAT_UHER_ADPCM: WORD = 0x0210; // UHER informatic GmbH
pub const WAVE_FORMAT_QUARTERDECK: WORD = 0x0220; // Quarterdeck Corporation
pub const WAVE_FORMAT_ILINK_VC: WORD = 0x0230; // I-link Worldwide
pub const WAVE_FORMAT_RAW_SPORT: WORD = 0x0240; // Aureal Semiconductor
pub const WAVE_FORMAT_IPI_HSX: WORD = 0x0250; // Interactive Products, Inc.
pub const WAVE_FORMAT_IPI_RPELP: WORD = 0x0251; // Interactive Products, Inc.
pub const WAVE_FORMAT_CS2: WORD = 0x0260; // Consistent Software
pub const WAVE_FORMAT_SONY_SCX: WORD = 0x0270; // Sony Corp.
pub const WAVE_FORMAT_FM_TOWNS_SND: WORD = 0x0300; // Fujitsu Corp.
pub const WAVE_FORMAT_BTV_DIGITAL: WORD = 0x0400; // Brooktree Corporation
pub const WAVE_FORMAT_QDESIGN_MUSIC: WORD = 0x0450; // QDesign Corporation
pub const WAVE_FORMAT_VME_VMPCM: WORD = 0x0680; // AT&T Labs, Inc.
pub const WAVE_FORMAT_TPC: WORD = 0x0681; // AT&T Labs, Inc.
pub const WAVE_FORMAT_OLIGSM: WORD = 0x1000; // Ing C. Olivetti & C., S.p.A.
pub const WAVE_FORMAT_OLIADPCM: WORD = 0x1001; // Ing C. Olivetti & C., S.p.A.
pub const WAVE_FORMAT_OLICELP: WORD = 0x1002; // Ing C. Olivetti & C., S.p.A.
pub const WAVE_FORMAT_OLISBC: WORD = 0x1003; // Ing C. Olivetti & C., S.p.A.
pub const WAVE_FORMAT_OLIOPR: WORD = 0x1004; // Ing C. Olivetti & C., S.p.A.
pub const WAVE_FORMAT_LH_CODEC: WORD = 0x1100; // Lernout & Hauspie
pub const WAVE_FORMAT_NORRIS: WORD = 0x1400; // Norris Communications, Inc.
pub const WAVE_FORMAT_SOUNDSPACE_MUSICOMPRESS: WORD = 0x1500; // AT&T Labs, Inc.
pub const WAVE_FORMAT_DVM: WORD = 0x2000; // FAST Multimedia AG
pub const WAVE_FORMAT_EXTENSIBLE: WORD = 0xFFFE; // Microsoft
pub const WAVE_FORMAT_DEVELOPMENT: WORD = 0xFFFF;

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{align_of, size_of, offset_of};

    #[test]
    fn struct_sizes_and_alignments() {
        assert_eq!(size_of::<WAVEFILTER>(), 32);
        assert_eq!(align_of::<WAVEFILTER>(), 1);
        assert_eq!(size_of::<WAVEFILTER_VOLUME>(), 36);
        assert_eq!(size_of::<VOLUMEWAVEFILTER>(), 36);
        assert_eq!(size_of::<WAVEFILTER_ECHO>(), 40);
        assert_eq!(size_of::<ECHOWAVEFILTER>(), 40);
        assert_eq!(size_of::<WAVEFORMATEX>(), 18);
        assert_eq!(align_of::<WAVEFORMATEX>(), 1);
        assert_eq!(size_of::<GUID>(), 16);
        assert_eq!(align_of::<GUID>(), 4);
        assert_eq!(size_of::<WAVEFORMATEXTENSIBLE>(), 40);
        assert_eq!(size_of::<WAVEFORMATEXTENSIBLE_Samples>(), 2);
        assert_eq!(size_of::<MPEGLAYER3WAVEFORMAT>(), 30);
        assert_eq!(align_of::<MPEGLAYER3WAVEFORMAT>(), 1);
    }

    #[test]
    fn field_offsets() {
        assert_eq!(offset_of!(WAVEFILTER, cbStruct), 0);
        assert_eq!(offset_of!(WAVEFILTER, dwFilterTag), 4);
        assert_eq!(offset_of!(WAVEFILTER, fdwFilter), 8);
        assert_eq!(offset_of!(WAVEFILTER, dwReserved), 12);
        assert_eq!(offset_of!(WAVEFILTER_VOLUME, wfltr), 0);
        assert_eq!(offset_of!(WAVEFILTER_VOLUME, dwVolume), 32);
        assert_eq!(offset_of!(WAVEFILTER_ECHO, dwVolume), 32);
        assert_eq!(offset_of!(WAVEFILTER_ECHO, dwDelay), 36);
        assert_eq!(offset_of!(WAVEFORMATEX, wFormatTag), 0);
        assert_eq!(offset_of!(WAVEFORMATEX, nChannels), 2);
        assert_eq!(offset_of!(WAVEFORMATEX, nSamplesPerSec), 4);
        assert_eq!(offset_of!(WAVEFORMATEX, nAvgBytesPerSec), 8);
        assert_eq!(offset_of!(WAVEFORMATEX, nBlockAlign), 12);
        assert_eq!(offset_of!(WAVEFORMATEX, wBitsPerSample), 14);
        assert_eq!(offset_of!(WAVEFORMATEX, cbSize), 16);
        assert_eq!(offset_of!(GUID, f1), 0);
        assert_eq!(offset_of!(GUID, f2), 4);
        assert_eq!(offset_of!(GUID, f3), 6);
        assert_eq!(offset_of!(GUID, f4), 8);
        assert_eq!(offset_of!(WAVEFORMATEXTENSIBLE, Format), 0);
        assert_eq!(offset_of!(WAVEFORMATEXTENSIBLE, Samples), 18);
        assert_eq!(offset_of!(WAVEFORMATEXTENSIBLE, dwChannelMask), 20);
        assert_eq!(offset_of!(WAVEFORMATEXTENSIBLE, SubFormat), 24);
        assert_eq!(offset_of!(MPEGLAYER3WAVEFORMAT, cbSize), 16);
        assert_eq!(offset_of!(MPEGLAYER3WAVEFORMAT, wID), 18);
        assert_eq!(offset_of!(MPEGLAYER3WAVEFORMAT, fdwFlags), 20);
        assert_eq!(offset_of!(MPEGLAYER3WAVEFORMAT, nBlockSize), 24);
        assert_eq!(offset_of!(MPEGLAYER3WAVEFORMAT, nFramesPerBlock), 26);
        assert_eq!(offset_of!(MPEGLAYER3WAVEFORMAT, nCodecDelay), 28);
    }

    #[test]
    fn extensible_union_aliases() {
        let mut e = WAVEFORMATEXTENSIBLE::default();
        e.set_w_valid_bits_per_sample(24);
        assert_eq!(e.w_valid_bits_per_sample(), 24);
        assert_eq!(e.w_samples_per_block(), 24);
        assert_eq!(e.w_reserved(), 24);
        e.set_w_reserved(0);
        assert_eq!(e.w_valid_bits_per_sample(), 0);
    }

    #[test]
    fn format_tags_spot_check() {
        assert_eq!(WAVE_FILTER_UNKNOWN, 0x0000);
        assert_eq!(WAVE_FILTER_DEVELOPMENT, 0xFFFF);
        assert_eq!(WAVE_FILTER_VOLUME, 0x0001);
        assert_eq!(WAVE_FILTER_ECHO, 0x0002);
        assert_eq!(WAVE_FORMAT_UNKNOWN, 0x0000);
        assert_eq!(WAVE_FORMAT_ADPCM, 0x0002);
        assert_eq!(WAVE_FORMAT_IEEE_FLOAT, 0x0003);
        assert_eq!(WAVE_FORMAT_MPEGLAYER3, 0x0055);
        assert_eq!(WAVE_FORMAT_IMA_ADPCM, WAVE_FORMAT_DVI_ADPCM);
        assert_eq!(WAVE_FORMAT_EXTENSIBLE, 0xFFFE);
        assert_eq!(WAVE_FORMAT_DEVELOPMENT, 0xFFFF);
        assert_eq!(WAVE_FORMAT_DVM, 0x2000);
    }
}
