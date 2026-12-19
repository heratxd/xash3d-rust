//! Порт `xash3d/mainui/BMPUtils.h` (178 строк) — single-header BMP library.
//!
//! В заголовке только инлайн-логика класса [`CBMP`]: конструктор
//! (строки 59–87), деструктор (89), `Increase` (91–128), `RemapLogo`
//! (130–147) и пять inline-аксессоров (149–173). Объявление без тела
//! `LoadFile` (57, «implemented in library!») реализовано в REALIZATION
//! PASS поверх `std::fs`, повторяя семантику `CBMP::LoadFile` из
//! `mainui/Utils.cpp:384` (см. [`CBMP::LoadFile`]).
//!
//! Соответствия C → Rust:
//! - `byte *data` + `new[]`/`delete[]` → владелец `Vec<u8>` (деструктор
//!   строки 89 и проверка `if(data)` не нужны: `Vec` всегда валиден
//!   после конструктора, освобождение — при drop).
//! - Указатели-аксессоры (`GetBitmap`/`GetBitmapHdr`/`GetTextureData`/
//!   `GetPaletteData`) → срезы `&[u8]`/`&mut [u8]`; заголовок
//!   возвращается распарсенной копией [`bmp_t`] (снапшот, не указатель:
//!   правки через него в оригинал не пишутся, для правок — `get_bitmap_mut`).
//! - `#pragma pack(1)` → `#[repr(C, packed(1))]`; сериализация
//!   заголовка в байты — [`bmp_t::to_bytes`]/[`bmp_t::from_bytes`].
//! - Беззнаковая арифметика C (`uint`, wrap при переполнении) →
//!   явные `wrapping_*`, чтобы debug-сборка не паниковала на тех же
//!   огромных размерах, где C молча заворачивает.

#![allow(non_snake_case, non_camel_case_types)]

/// `#define BI_SIZE 40` (строка 22) — размер bitmap info header.
pub const BI_SIZE: u32 = 40;

/// Размер packed-структуры [`bmp_t`] в байтах: `sizeof(bmp_t)` оригинала —
/// лежит в основании `bitmapDataOffset` конструктора (строка 71) и
/// `GetPaletteData` (172). Поле-адаптер сериализации, не макрос оригинала.
pub const BMP_T_SIZE: usize = 54;

/// Размер packed-структуры [`rgbquad_t`] в байтах (строки 45–51):
/// четыре `byte` подряд, полей-«адаптеров» у неё нет.
pub const RGBQUAD_T_SIZE: usize = 4;

// dedup: `word` объявлен прямо в этом файле (строка 23); тот же typedef
// дублируется в `xash3d/common/const.h:745`.
// integrator: dedup with common const.h — C: `typedef unsigned short word;`
/// `typedef unsigned short word;` (строка 23).
pub type word = u16;

// dedup: `byte`/`uint` в BMPUtils.h не объявлены (приходят через
// включающие заголовки, напр. `mainui/extdll_menu.h:79-80`).
// integrator: dedup with xash3d_types.h (`byte`, строка 4 там) /
// common.h:133 (`uint`) — C: `typedef unsigned char byte;`
/// `typedef unsigned char byte;` (внешний для этого заголовка).
pub type byte = u8;

// dedup: см. комментарий выше про `byte`.
/// `typedef unsigned int uint;` (внешний для этого заголовка).
pub type uint = u32;

/// Packed-заголовок BMP (строки 26–43, `#pragma pack(push,1)` на 25,
/// `pack(pop)` на 52). Порядок и типы полей — как в оригинале, включая
/// однобайтный `char id[2]` как `[i8; 2]` (комментарии-отсылки к
/// `bmfh`/`bmih` у полей сохранены в doc-комментариях).
#[repr(C, packed(1))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct bmp_t {
    /// `char id[2];` — `bmfh.bfType` (строка 28).
    pub id: [i8; 2],
    /// `uint fileSize;` — `bmfh.bfSize` (29).
    pub fileSize: uint,
    /// `uint reserved0;` — `bmfh.bfReserved1 + bmfh.bfReserved2` (30).
    pub reserved0: uint,
    /// `uint bitmapDataOffset;` — `bmfh.bfOffBits` (31).
    pub bitmapDataOffset: uint,
    /// `uint bitmapHeaderSize;` — `bmih.biSize` (32).
    pub bitmapHeaderSize: uint,
    /// `uint width;` — `bmih.biWidth` (33).
    pub width: uint,
    /// `int height;` — `bmih.biHeight` (34).
    pub height: i32,
    /// `word planes;` — `bmih.biPlanes` (35).
    pub planes: word,
    /// `word bitsPerPixel;` — `bmih.biBitCount` (36).
    pub bitsPerPixel: word,
    /// `uint compression;` — `bmih.biCompression` (37).
    pub compression: uint,
    /// `uint bitmapDataSize;` — `bmih.biSizeImage` (38).
    pub bitmapDataSize: uint,
    /// `uint hRes;` — `bmih.biXPelsPerMeter` (39).
    pub hRes: uint,
    /// `uint vRes;` — `bmih.biYPelsPerMeter` (40).
    pub vRes: uint,
    /// `uint colors;` — `bmih.biClrUsed` (41).
    pub colors: uint,
    /// `uint importantColors;` — `bmih.biClrImportant` (42).
    pub importantColors: uint,
}

impl bmp_t {
    /// Сериализовать packed-заголовок в 54 байта little-endian — то, что
    /// в C делает `memcpy(data, &bhdr, sizeof(bhdr))` (строки 85, 110).
    /// Адаптер для `Vec<u8>`-хранения; в оригинале отдельной функции нет.
    pub fn to_bytes(&self) -> [u8; BMP_T_SIZE] {
        let mut out = [0u8; BMP_T_SIZE];
        out[0] = self.id[0] as u8;
        out[1] = self.id[1] as u8;
        out[2..6].copy_from_slice(&self.fileSize.to_le_bytes());
        out[6..10].copy_from_slice(&self.reserved0.to_le_bytes());
        out[10..14].copy_from_slice(&self.bitmapDataOffset.to_le_bytes());
        out[14..18].copy_from_slice(&self.bitmapHeaderSize.to_le_bytes());
        out[18..22].copy_from_slice(&self.width.to_le_bytes());
        out[22..26].copy_from_slice(&self.height.to_le_bytes());
        out[26..28].copy_from_slice(&self.planes.to_le_bytes());
        out[28..30].copy_from_slice(&self.bitsPerPixel.to_le_bytes());
        out[30..34].copy_from_slice(&self.compression.to_le_bytes());
        out[34..38].copy_from_slice(&self.bitmapDataSize.to_le_bytes());
        out[38..42].copy_from_slice(&self.hRes.to_le_bytes());
        out[42..46].copy_from_slice(&self.vRes.to_le_bytes());
        out[46..50].copy_from_slice(&self.colors.to_le_bytes());
        out[50..54].copy_from_slice(&self.importantColors.to_le_bytes());
        out
    }

    /// Разобрать заголовок из первых 54 байт — обратная операция к
    /// `(bmp_t*)data` (строки 156, 93, 136). Паникует при длине < 54
    /// (в C там было бы UB при разыменовании короткого буфера).
    pub fn from_bytes(bytes: &[u8]) -> Self {
        fn u16_at(b: &[u8], o: usize) -> u16 {
            u16::from_le_bytes([b[o], b[o + 1]])
        }
        fn u32_at(b: &[u8], o: usize) -> u32 {
            u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
        }
        bmp_t {
            id: [bytes[0] as i8, bytes[1] as i8],
            fileSize: u32_at(bytes, 2),
            reserved0: u32_at(bytes, 6),
            bitmapDataOffset: u32_at(bytes, 10),
            bitmapHeaderSize: u32_at(bytes, 14),
            width: u32_at(bytes, 18),
            height: u32_at(bytes, 22) as i32,
            planes: u16_at(bytes, 26),
            bitsPerPixel: u16_at(bytes, 28),
            compression: u32_at(bytes, 30),
            bitmapDataSize: u32_at(bytes, 34),
            hRes: u32_at(bytes, 38),
            vRes: u32_at(bytes, 42),
            colors: u32_at(bytes, 46),
            importantColors: u32_at(bytes, 50),
        }
    }
}

/// Одна запись палитры (строки 45–51, тоже под `#pragma pack(1)`):
/// порядок байт `b, g, r, reserved`.
#[repr(C, packed(1))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct rgbquad_t {
    /// `byte b;` (47).
    pub b: byte,
    /// `byte g;` (48).
    pub g: byte,
    /// `byte r;` (49).
    pub r: byte,
    /// `byte reserved;` (50); `RemapLogo` его не трогает.
    pub reserved: byte,
}

/// BMP-картинка в памяти (класс `CBMP`, строки 54–178). Владеет всем
/// буфером целиком (заголовок + опциональная палитра + пиксели) —
/// ровно тем, что в C хранит `byte *data` (строка 177).
pub struct CBMP {
    /// `byte *data;` (177) — `new byte[bhdr.fileSize]`.
    data: Vec<u8>,
}

impl CBMP {
    /// `static CBMP* LoadFile( const char *filename );` (строка 57) —
    /// объявление без тела в этом заголовке («implemented in library!»);
    /// тело живёт в `mainui/Utils.cpp:384-411` через
    /// `EngFuncs::COM_LoadFile`/`COM_FreeFile`. Реализация повторяет его
    /// семантику поверх `std::fs::read` вместо движкового `COM_LoadFile`:
    /// файл не читается → `None`; длина < `sizeof(bmp_t)` (54) → `None`;
    /// сигнатура не `BM` → `None`; нулевые `width`/`height` → `None`;
    /// иначе `CBMP::new(width, height)` и `memcpy` байтов файла в буфер.
    /// `None` соответствует `NULL`.
    ///
    /// Отступления от C только там, где оригинал — UB: если файл длиннее
    /// буфера `new CBMP(w,h)` (например, 8-битный с палитрой у маленькой
    /// картинки), в C `memcpy` переполняет кучу; здесь буфер дорастает
    /// до длины файла. Отрицательная `height` (top-down BMP, в C проходит
    /// проверку `!height`) даёт аллокацию по модулю; заголовок всё равно
    /// перезаписывается байтами файла через `memcpy`. Ранние возвраты в C
    /// текут буфером `COM_LoadFile` (нет `COM_FreeFile` в ветках отказа) —
    /// в Rust байты просто дропаются.
    pub fn LoadFile(filename: &std::ffi::CStr) -> Option<Self> {
        #[cfg(unix)]
        let path = {
            use std::os::unix::ffi::OsStrExt;
            std::path::Path::new(std::ffi::OsStr::from_bytes(filename.to_bytes()))
        };
        #[cfg(not(unix))]
        let path = std::path::Path::new(filename.to_str()?);
        // cannot load: COM_LoadFile вернул NULL (Utils.cpp:390-391)
        let bytes = std::fs::read(path).ok()?;
        // too small for BMP (394-395)
        if bytes.len() < BMP_T_SIZE {
            return None;
        }
        let hdr = bmp_t::from_bytes(&bytes);
        // not a BMP (398-399)
        if hdr.id != [b'B' as i8, b'M' as i8] {
            return None;
        }
        // bogus data (402-403): width — uint, height — int, !высота значит == 0
        if hdr.width == 0 || hdr.height == 0 {
            return None;
        }
        // new CBMP(bmp->width, bmp->height) (405): height в C — int,
        // передаётся в uint-конструктор; для отрицательной высоты берём
        // модуль, итог всё равно перезатрёт memcpy ниже.
        let mut ret = Self::new(hdr.width, hdr.height.unsigned_abs());
        if bytes.len() > ret.data.len() {
            ret.data.resize(bytes.len(), 0);
        }
        // memcpy(ret->GetBitmap(), bmp, length) (406)
        ret.data[..bytes.len()].copy_from_slice(&bytes);
        // COM_FreeFile(bmp) (408) — в Rust буфер дропается
        Some(ret)
    }

    /// Snake_case alias к [`CBMP::LoadFile`].
    pub fn load_file(filename: &std::ffi::CStr) -> Option<Self> {
        Self::LoadFile(filename)
    }

    /// Конструктор `CBMP(uint w, uint h)` (строки 59–87): собирает
    /// 32-битный RGBA BMP с нуля, ширина выравнивается вверх до
    /// кратной 4 (`(w + 3) & ~3`, строка 68).
    pub fn new(w: uint, h: uint) -> Self {
        let cbPalBytes: usize = 0; // UNUSED в оригинале (строка 63)
        let pixel_size: uint = 4; // Always RGBA (64)

        let width = w.wrapping_add(3) & !3u32;
        let bitmapDataOffset = (BMP_T_SIZE + cbPalBytes) as u32; // sizeof(bmp_t)+cbPalBytes (71)
        // bhdr.width * bhdr.height * pixel_size (72); height в C — int,
        // после конверсии к uint то же значение modulo 2^32, что и h.
        let bitmapDataSize = width.wrapping_mul(h).wrapping_mul(pixel_size);
        let fileSize = bitmapDataOffset.wrapping_add(bitmapDataSize); // (73)

        let bhdr = bmp_t {
            id: [b'B' as i8, b'M' as i8], // (66-67)
            fileSize,
            reserved0: 0,                     // constant (76)
            bitmapDataOffset,
            bitmapHeaderSize: BI_SIZE,        // must be 40! (70)
            width,
            height: h as i32,                 // bhdr.height = h (69)
            planes: 1,                        // (77)
            bitsPerPixel: (pixel_size * 8) as word, // (78)
            compression: 0,                   // (79)
            bitmapDataSize,
            hRes: 0,                          // bhdr.hRes = bhdr.vRes = 0 (80)
            vRes: 0,
            colors: if pixel_size == 1 { 256 } else { 0 }, // (81), pixel_size==4 → 0
            importantColors: 0,               // (82)
        };

        // data = new byte[bhdr.fileSize] (84)
        let mut data = vec![0u8; fileSize as usize];
        // memcpy(data, &bhdr, sizeof(bhdr)) (85)
        data[..BMP_T_SIZE].copy_from_slice(&bhdr.to_bytes());
        // memset(data + bhdr.bitmapDataOffset, 0, bhdr.bitmapDataSize) (86);
        // буфер и так нулевой — вызов сохранён для соответствия оригиналу.
        let off = bhdr.bitmapDataOffset as usize;
        data[off..off + bhdr.bitmapDataSize as usize].fill(0);

        CBMP { data }
    }

    /// `Increase(uint w, uint h)` (строки 91–128): увеличивает размеры,
    /// копируя старую текстуру в конец новой («to keep texcoords still
    /// valid, we copy old texture through the end», 117). Требует
    /// `width`/`height` не меньше старых — `assert` оригинала (106-107)
    /// стал паникой `assert!`.
    pub fn Increase(&mut self, w: uint, h: uint) {
        let hdr = self.get_bitmap_hdr(); // GetBitmapHdr() (93)
        let pixel_size: uint = 4; // create 32 bit image everytime (96)

        let mut bhdr = hdr; // memcpy(&bhdr, hdr, sizeof(bhdr)) (98)
        bhdr.width = w.wrapping_add(3) & !3u32; // (100)
        bhdr.height = h as i32; // (101)
        bhdr.bitmapDataSize = bhdr.width.wrapping_mul(h).wrapping_mul(pixel_size); // (102)
        bhdr.fileSize = bhdr.bitmapDataOffset.wrapping_add(bhdr.bitmapDataSize); // (103)

        assert!(bhdr.width >= hdr.width); // (106)
        assert!(bhdr.height >= hdr.height); // (107)

        // byte *newData = new byte[bhdr.fileSize] (109). В C память не
        // инициализирована, а memset на строке 111 чистит только
        // sizeof(bhdr.bitmapDataSize) == 4 байта (sizeof(uint)) — баг
        // оригинала сохранён ниже как есть; в Rust буфер нулевой, т.е.
        // неинициализированные в C области здесь детерминированно нули.
        let mut new_data = vec![0u8; bhdr.fileSize as usize];
        // memcpy(newData, &bhdr, sizeof(bhdr)) (110)
        new_data[..BMP_T_SIZE].copy_from_slice(&bhdr.to_bytes());
        // memset(newData + bhdr.bitmapDataOffset, 0,
        //        sizeof(bhdr.bitmapDataSize)) (111) — только 4 байта!
        let off = bhdr.bitmapDataOffset as usize;
        if new_data.len() >= off + 4 {
            new_data[off..off + 4].fill(0);
        }

        // now copy texture (113-124): src = GetTextureData(), dst = newData + offset
        let src_off = hdr.bitmapDataOffset as usize;
        let copy_len = 4u32.wrapping_mul(hdr.width) as usize; // 4 * hdr->width (123)
        if hdr.height > 0 {
            for y in 0..hdr.height {
                // ydst = &dst[(y + (bhdr.height - hdr.height)) * bhdr.width * 4] (120)
                let dy = (y + (bhdr.height - hdr.height)) as u32;
                let dst_start = off + dy.wrapping_mul(bhdr.width).wrapping_mul(4) as usize;
                // ysrc = &src[y * hdr->width * 4] (121)
                let src_start = src_off + (y as u32).wrapping_mul(hdr.width).wrapping_mul(4) as usize;
                new_data[dst_start..dst_start + copy_len]
                    .copy_from_slice(&self.data[src_start..src_start + copy_len]);
            }
        }

        // delete []data; data = newData; (126-127) — Vec заменяется целиком
        self.data = new_data;
    }

    /// Snake_case alias к [`CBMP::Increase`].
    pub fn increase(&mut self, w: uint, h: uint) {
        self.Increase(w, h)
    }

    /// `RemapLogo(int r, int g, int b)` (строки 130–147): заполняет
    /// палитру градиентом `i/256` от чёрного к (r,g,b). Для картинок
    /// старше 8 бит — ранний выход по `bitsPerPixel > 8` (136-137).
    /// Поле `reserved` каждой записи не трогается, как в оригинале.
    pub fn RemapLogo(&mut self, r: i32, g: i32, b: i32) {
        // palette is always right after header (132,169-173)
        if self.get_bitmap_hdr().bitsPerPixel > 8 {
            return; // no palette (136-137)
        }
        for i in 0..256usize {
            let t = i as f32 / 256.0f32; // float t = (float)i/256.0f (141)
            let base = BMP_T_SIZE + i * 4; // запись rgbquad_t: b,g,r,reserved
            self.data[base + 2] = (r as f32 * t) as u8; // palette[i].r (143)
            self.data[base + 1] = (g as f32 * t) as u8; // palette[i].g (144)
            self.data[base + 0] = (b as f32 * t) as u8; // palette[i].b (145)
        }
    }

    /// Snake_case alias к [`CBMP::RemapLogo`].
    pub fn remap_logo(&mut self, r: i32, g: i32, b: i32) {
        self.RemapLogo(r, g, b)
    }

    /// `inline byte *GetBitmap()` (строки 149-152) — весь буфер.
    pub fn GetBitmap(&mut self) -> &mut [u8] {
        &mut self.data
    }

    /// Неизменяемый вариант [`CBMP::GetBitmap`].
    pub fn get_bitmap(&self) -> &[u8] {
        &self.data
    }

    /// Изменяемый вариант [`CBMP::GetBitmap`].
    pub fn get_bitmap_mut(&mut self) -> &mut [u8] {
        &mut self.data
    }

    /// `inline bmp_t *GetBitmapHdr()` (строки 154-157). В Rust —
    /// распарсенная копия заголовка (снапшот): указатель оригинала
    /// позволял писать сквозь него, здесь для правок — `get_bitmap_mut`.
    /// Паникует, если буфер короче 54 байт (в C — UB).
    pub fn GetBitmapHdr(&self) -> bmp_t {
        self.get_bitmap_hdr()
    }

    /// Snake_case вариант [`CBMP::GetBitmapHdr`] (возвращает копию).
    pub fn get_bitmap_hdr(&self) -> bmp_t {
        bmp_t::from_bytes(&self.data[..BMP_T_SIZE])
    }

    /// `inline byte *GetTextureData()` (строки 159-162):
    /// `data + GetBitmapHdr()->bitmapDataOffset`.
    pub fn GetTextureData(&mut self) -> &mut [u8] {
        let off = self.get_bitmap_hdr().bitmapDataOffset as usize;
        &mut self.data[off..]
    }

    /// Неизменяемый вариант [`CBMP::GetTextureData`].
    pub fn get_texture_data(&self) -> &[u8] {
        &self.data[self.get_bitmap_hdr().bitmapDataOffset as usize..]
    }

    /// Изменяемый вариант [`CBMP::GetTextureData`].
    pub fn get_texture_data_mut(&mut self) -> &mut [u8] {
        self.GetTextureData()
    }

    /// `inline uint GetTextureDataSize()` (строки 164-167):
    /// `GetBitmapHdr()->bitmapDataSize`.
    pub fn GetTextureDataSize(&self) -> uint {
        self.get_bitmap_hdr().bitmapDataSize
    }

    /// Snake_case alias к [`CBMP::GetTextureDataSize`].
    pub fn get_texture_data_size(&self) -> uint {
        self.GetTextureDataSize()
    }

    /// `inline rgbquad_t *GetPaletteData()` (строки 169-173):
    /// `(rgbquad_t*)(data + sizeof(bmp_t))` — «palette is always right
    /// after header». В Rust возвращается байтовый срез палитры
    /// (записи по 4 байта в порядке b,g,r,reserved — см. [`rgbquad_t`]);
    /// длина среза — до конца буфера, как неограниченный указатель
    /// оригинала, потребитель сам знает, что палитра — 256 записей.
    pub fn GetPaletteData(&mut self) -> &mut [u8] {
        &mut self.data[BMP_T_SIZE..]
    }

    /// Неизменяемый вариант [`CBMP::GetPaletteData`].
    pub fn get_palette_data(&self) -> &[u8] {
        &self.data[BMP_T_SIZE..]
    }

    /// Изменяемый вариант [`CBMP::GetPaletteData`].
    pub fn get_palette_data_mut(&mut self) -> &mut [u8] {
        self.GetPaletteData()
    }
}

// Деструктор `~CBMP() { if( data ) delete []data; }` (строка 89)
// отдельного impl не требует: `Vec<u8>` освобождает буфер при drop,
// а нулевого `data` после конструктора в оригинале не бывает.

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::size_of;

    #[test]
    fn packed_sizes_and_bi_size() {
        // #pragma pack(1): 2 + 13*4..-инвариант — bmp_t ровно 54 байта.
        assert_eq!(BI_SIZE, 40);
        assert_eq!(size_of::<bmp_t>(), 54);
        assert_eq!(size_of::<rgbquad_t>(), 4);
        assert_eq!(size_of::<word>(), 2);
        assert_eq!(size_of::<byte>(), 1);
        assert_eq!(size_of::<uint>(), 4);
    }

    #[test]
    fn bmp_header_roundtrip() {
        let h = bmp_t {
            id: [b'B' as i8, b'M' as i8],
            fileSize: 150,
            reserved0: 7,
            bitmapDataOffset: 54,
            bitmapHeaderSize: BI_SIZE,
            width: 8,
            height: -2,
            planes: 1,
            bitsPerPixel: 32,
            compression: 3,
            bitmapDataSize: 96,
            hRes: 2835,
            vRes: 2835,
            colors: 0,
            importantColors: 9,
        };
        let bytes = h.to_bytes();
        assert_eq!(bytes[0], b'B');
        assert_eq!(bytes[1], b'M');
        // Смещение width = 18, height = 22 (packed, без выравнивания).
        assert_eq!(u32::from_le_bytes(bytes[18..22].try_into().unwrap()), 8);
        assert_eq!(i32::from_le_bytes(bytes[22..26].try_into().unwrap()), -2);
        assert_eq!(bmp_t::from_bytes(&bytes), h);
    }

    #[test]
    fn rgbquad_field_order() {
        let q = rgbquad_t { b: 1, g: 2, r: 3, reserved: 4 };
        assert_eq!((q.b, q.g, q.r, q.reserved), (1, 2, 3, 4));
    }

    #[test]
    fn new_pads_width_and_fills_header() {
        let bmp = CBMP::new(5, 3);
        let hdr = bmp.GetBitmapHdr();
        // Поля packed(1)-структуры читаем копией в локалку: `assert_eq!`
        // берёт ссылку, а ссылка на не-выровненное поле — E0793.
        let width = hdr.width;
        let height = hdr.height;
        let bitmapHeaderSize = hdr.bitmapHeaderSize;
        let bitmapDataOffset = hdr.bitmapDataOffset;
        let bitmapDataSize = hdr.bitmapDataSize;
        let fileSize = hdr.fileSize;
        let reserved0 = hdr.reserved0;
        let planes = hdr.planes;
        let bitsPerPixel = hdr.bitsPerPixel;
        let compression = hdr.compression;
        let hRes = hdr.hRes;
        let vRes = hdr.vRes;
        let colors = hdr.colors;
        let importantColors = hdr.importantColors;
        assert_eq!(hdr.id, [b'B' as i8, b'M' as i8]);
        assert_eq!(width, 8); // (5 + 3) & ~3
        assert_eq!(height, 3);
        assert_eq!(bitmapHeaderSize, BI_SIZE);
        assert_eq!(bitmapDataOffset, 54);
        assert_eq!(bitmapDataSize, 8 * 3 * 4);
        assert_eq!(fileSize, 54 + 96);
        assert_eq!(reserved0, 0);
        assert_eq!(planes, 1);
        assert_eq!(bitsPerPixel, 32);
        assert_eq!(compression, 0);
        assert_eq!(hRes, 0);
        assert_eq!(vRes, 0);
        assert_eq!(colors, 0); // pixel_size == 4, не 1
        assert_eq!(importantColors, 0);
        assert_eq!(bmp.get_bitmap().len(), 150);
        assert_eq!(bmp.GetTextureDataSize(), 96);
        assert!(bmp.get_texture_data().iter().all(|&x| x == 0));
    }

    #[test]
    fn new_exact_multiple_width_unchanged() {
        let bmp = CBMP::new(4, 2);
        let width = bmp.get_bitmap_hdr().width;
        assert_eq!(width, 4);
        assert_eq!(bmp.GetTextureDataSize(), 4 * 2 * 4);
        assert_eq!(bmp.get_bitmap().len(), 54 + 32);
    }

    #[test]
    fn increase_copies_old_rows_to_end() {
        let mut bmp = CBMP::new(4, 2);
        for (i, px) in bmp.GetTextureData().iter_mut().enumerate() {
            *px = i as u8;
        }
        bmp.Increase(8, 4);
        let hdr = bmp.get_bitmap_hdr();
        let width = hdr.width;
        let height = hdr.height;
        let bitmapDataSize = hdr.bitmapDataSize;
        let fileSize = hdr.fileSize;
        assert_eq!(width, 8);
        assert_eq!(height, 4);
        assert_eq!(bitmapDataSize, 8 * 4 * 4);
        assert_eq!(fileSize, 54 + 128);
        assert_eq!(bmp.get_bitmap().len(), 182);
        let tex = bmp.get_texture_data();
        // Новые строки сверху пусты (в Rust — нули, см. про баг memset).
        assert!(tex[..64].iter().all(|&x| x == 0));
        // Старый ряд 0 лежит в строке y=2, старый ряд 1 — в строке y=3.
        assert_eq!(&tex[64..80], &(0u8..16).collect::<Vec<u8>>()[..]);
        assert_eq!(&tex[96..112], &(16u8..32).collect::<Vec<u8>>()[..]);
    }

    #[test]
    #[should_panic]
    fn increase_rejects_smaller_height() {
        let mut bmp = CBMP::new(4, 2);
        bmp.Increase(4, 1); // assert(bhdr.height >= hdr->height), строка 107
    }

    #[test]
    fn remap_logo_noop_for_32bpp() {
        let mut bmp = CBMP::new(4, 4); // bitsPerPixel = 32
        for (i, px) in bmp.GetTextureData().iter_mut().enumerate() {
            *px = (i * 7 % 251) as u8;
        }
        let before: Vec<u8> = bmp.get_bitmap().to_vec();
        bmp.RemapLogo(255, 255, 255);
        assert_eq!(bmp.get_bitmap(), &before[..]);
    }

    #[test]
    fn remap_logo_gradient_for_8bpp() {
        let mut bmp = CBMP::new(64, 64);
        // Сделать заголовок 8-битным: bitsPerPixel по смещению 28.
        bmp.get_bitmap_mut()[28] = 8;
        bmp.get_bitmap_mut()[29] = 0;
        bmp.remap_logo(255, 128, 0);
        let pal = bmp.get_palette_data();
        // Запись 0: всё по нулям; reserved не тронут.
        assert_eq!(&pal[0..4], &[0, 0, 0, 0]);
        // Запись 128: t = 0.5 → r = 127 (127.5 trunc), g = 64, b = 0.
        let e = 128 * 4;
        assert_eq!(pal[e + 2], 127); // r
        assert_eq!(pal[e + 1], 64); // g
        assert_eq!(pal[e], 0); // b
        assert_eq!(pal[e + 3], 0); // reserved
        // Запись 255: t = 255/256 → r = 254, g = 127.
        let e = 255 * 4;
        assert_eq!(pal[e + 2], 254);
        assert_eq!(pal[e + 1], 127);
    }

    fn write_temp_bmp(tag: &str, bytes: &[u8]) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!(
            "w3_b128_loadfile_{}_{}.bmp",
            std::process::id(),
            tag
        ));
        std::fs::write(&path, bytes).expect("write temp bmp");
        path
    }

    fn load_path(path: &std::path::Path) -> Option<CBMP> {
        let c = std::ffi::CString::new(path.as_os_str().as_encoded_bytes()).unwrap();
        CBMP::LoadFile(&c)
    }

    #[test]
    fn load_file_roundtrip_from_disk() {
        // CBMP::new-avatar файла: Populate текстуру, записать на диск,
        // LoadFile (Utils.cpp:384) должен вернуть тот же буфер целиком.
        let mut src = CBMP::new(4, 2);
        for (i, px) in src.GetTextureData().iter_mut().enumerate() {
            *px = (i * 3 + 1) as u8;
        }
        let expected: Vec<u8> = src.get_bitmap().to_vec();
        let path = write_temp_bmp("roundtrip", &expected);
        let loaded = load_path(&path);
        let _ = std::fs::remove_file(&path);
        let loaded = loaded.expect("valid BMP must load");
        assert_eq!(loaded.get_bitmap(), &expected[..]);
        let hdr = loaded.get_bitmap_hdr();
        let width = hdr.width;
        let height = hdr.height;
        assert_eq!(width, 4);
        assert_eq!(height, 2);
        assert_eq!(loaded.GetTextureDataSize(), 4 * 2 * 4);
        // snake_case alias ведёт туда же
        let path = write_temp_bmp("roundtrip_alias", &expected);
        let c = std::ffi::CString::new(path.as_os_str().as_encoded_bytes()).unwrap();
        let loaded2 = CBMP::load_file(&c);
        let _ = std::fs::remove_file(&path);
        assert_eq!(loaded2.expect("alias loads").get_bitmap(), &expected[..]);
    }

    #[test]
    fn load_file_rejects_missing_short_bad_magic_and_zero_dims() {
        // Нет файла: COM_LoadFile == NULL → None.
        let missing = std::env::temp_dir().join(format!(
            "w3_b128_loadfile_{}_missing.bmp",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&missing);
        assert!(load_path(&missing).is_none());

        let valid = CBMP::new(4, 2).get_bitmap().to_vec();

        // Короче sizeof(bmp_t): Utils.cpp:394 → None.
        let path = write_temp_bmp("short", &valid[..BMP_T_SIZE - 1]);
        let r = load_path(&path);
        let _ = std::fs::remove_file(&path);
        assert!(r.is_none(), "short file must be rejected");

        // Сигнатура не BM: Utils.cpp:398 → None.
        let mut bad = valid.clone();
        bad[1] = b'X';
        let path = write_temp_bmp("badmagic", &bad);
        let r = load_path(&path);
        let _ = std::fs::remove_file(&path);
        assert!(r.is_none(), "bad magic must be rejected");

        // Нулевая ширина: Utils.cpp:402 → None.
        let mut hdr = bmp_t::from_bytes(&valid);
        hdr.width = 0;
        let mut bad = valid.clone();
        bad[..BMP_T_SIZE].copy_from_slice(&hdr.to_bytes());
        let path = write_temp_bmp("zerowidth", &bad);
        let r = load_path(&path);
        let _ = std::fs::remove_file(&path);
        assert!(r.is_none(), "zero width must be rejected");

        // Нулевая высота: Utils.cpp:402 → None.
        let mut hdr = bmp_t::from_bytes(&valid);
        hdr.height = 0;
        let mut bad = valid.clone();
        bad[..BMP_T_SIZE].copy_from_slice(&hdr.to_bytes());
        let path = write_temp_bmp("zeroheight", &bad);
        let r = load_path(&path);
        let _ = std::fs::remove_file(&path);
        assert!(r.is_none(), "zero height must be rejected");
    }
}
