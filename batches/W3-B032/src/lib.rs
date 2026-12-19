//! Порт `xash3d/engine/client/s_mouth.c` (155 строк) — lip-sync рта
//! говорящей сущности по амплитуде звука (`mouth_t` в `cl_entity_t`).
//!
//! Логика (REAL, чистая математика, без движка):
//! обе версии (`8`/`16`) усредняют `abs(sample)` по [`CAVGSAMPLES`]=10
//! эпизодически взятым сэмплам: идут по буферу с переменным шагом
//! `80 + (byte(sample) & 0x1F)`, суммируют модули, а когда счётчик
//! доходит до 10 — `mouthopen = sndavg / 10` (байт, 0..255) и сброс
//! накопителей. Накопление переживает вызовы: частичный проход
//! (`sndcount < 10`) только добавляет в `sndavg`/`sndcount`.
//! Разница 16-битной версии — перед модулем и шагом сэмпл сначала
//! клампится `bound(-32767, x, 0x7ffe)` и сдвигается `>> 8`
//! (шаг считается уже по *сдвинутому* значению — как в C).
//!
//! Движковые зависимости (`CL_GetEntityByIndex`, `channel_t`,
//! `S_GetOutputData`) вынесены в минимальные трейты с меткой `dedup`
//! (см. раздел ниже): на центральной сборке заменить на канонические.

#![allow(dead_code)]

// --- dedup: минимальные движковые зависимости -----------------------------
// Канон: `common/const.h` (`CHAN_VOICE`:625, `CHAN_STREAM`:628),
// `common/cl_entity.h:27-32` (`mouth_t`), `engine/client/sound.h:149-190`
// (`mixer_t`/`channel_t`) и `s_utils.c:267` (`S_GetOutputData`).
// При дедупликации локальные копии заменить каноническими типами.

/// DEDUP(const.h): канал голоса.
pub const CHAN_VOICE: i32 = 2;
/// DEDUP(const.h): канал стрима.
pub const CHAN_STREAM: i32 = 5;

/// DEDUP(cl_entity.h): C `byte` = `unsigned char`.
pub type Byte = u8;

/// DEDUP: доступ к рту сущности по индексу.
/// Канон — `CL_GetEntityByIndex(entnum) -> cl_entity_t*`, здесь только
/// его `mouth` (`mouth_t*`); `None` = сущности нет.
pub trait MouthEntities {
    fn mouth_mut(&mut self, entnum: i32) -> Option<&mut Mouth>;
}

/// DEDUP(sound.h): поля `channel_t`, нужные `s_mouth.c`.
/// `mixer_sample`/`current_word_sample` — `double sample` из `mixer_t`;
/// `current_word_sample` = `None`, когда `currentWord == NULL`.
pub trait MouthChannel {
    fn entnum(&self) -> i32;
    fn entchannel(&self) -> i32;
    fn is_sentence(&self) -> bool;
    fn current_word_sample(&self) -> Option<f64>;
    fn mixer_sample(&self) -> f64;
    /// C `qboolean use_loop` (канон `qboolean` = int); здесь bool.
    fn use_loop(&self) -> bool;
}

/// DEDUP(s_utils.c): `S_GetOutputData(pSource, &pdata, pos, count, use_loop)`
/// для 8-битных данных. `Some(slice)` — ровно когда C выставляет
/// `*pData != NULL` (обрезанный count > 0); срез — вернувшаяся область
/// от уже сконвертированной позиции (looping внутри — забота источника).
pub trait MouthSource8 {
    fn output_data(&self, pos: i32, count: i32, use_loop: bool) -> Option<&[i8]>;
}

/// DEDUP(s_utils.c): то же для 16-битных данных.
pub trait MouthSource16 {
    fn output_data(&self, pos: i32, count: i32, use_loop: bool) -> Option<&[i16]>;
}

// --- s_mouth.c --------------------------------------------------------------

/// `CAVGSAMPLES` (s_mouth.c:23): число сэмплов в скользящем среднем.
pub const CAVGSAMPLES: i32 = 10;

/// Базовый шаг прохода по буферу (s_mouth.c: `i += 80 + ((byte)data & 0x1F)`).
const STEP_BASE: usize = 80;

/// `mouth_t` (cl_entity.h:27-32), поля и порядок — 1:1.
/// `mouthopen`: 0 = рот закрыт, 255 = рот раскрыт;
/// `sndcount`: счётчик скользящего среднего; `sndavg`: его сумма.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mouth {
    pub mouthopen: Byte,
    pub sndcount: Byte,
    pub sndavg: i32,
}

impl Mouth {
    pub const fn new() -> Self {
        Self {
            mouthopen: 0,
            sndcount: 0,
            sndavg: 0,
        }
    }

    /// Сброс всех трёх полей (тело `SND_InitMouth` при найденной сущности).
    pub fn reset(&mut self) {
        self.mouthopen = 0;
        self.sndavg = 0;
        self.sndcount = 0;
    }

    /// Только закрыть рот (тело `SND_CloseMouth`); накопители не трогаются.
    pub fn close(&mut self) {
        self.mouthopen = 0;
    }
}

/// Условие каналов из `SND_InitMouth`/`SND_CloseMouth`: VOICE или STREAM.
pub fn is_mouth_channel(entchannel: i32) -> bool {
    entchannel == CHAN_VOICE || entchannel == CHAN_STREAM
}

/// Кламп 16-битного сэмпла из `SND_MoveMouth16`:
/// `bound(-32767, data, 0x7ffe)` (макрос `boundmin(boundmax(..))`, mathlib.h:121).
pub fn clamp16(data: i16) -> i16 {
    data.clamp(-32767, 0x7ffe)
}

/// Даунсэмпл из `SND_MoveMouth16`: `(bound(-32767, data, 0x7ffe) >> 8)`,
/// арифметический сдвиг i32: диапазон результата -128..=127
/// (`-32767 >> 8 == -128`).
pub fn downsample16(data: i16) -> i32 {
    (clamp16(data) as i32) >> 8
}

/// Финал прохода, общий для 8/16 (s_mouth.c:96-104 / 144-152):
/// `sndavg += savg; sndcount = (byte)scount;` и при `sndcount >= 10` —
/// `mouthopen = (byte)(sndavg / CAVGSAMPLES)`, сброс обоих накопителей.
/// `sndavg +=` — `wrapping_add`: в C знаковое переполнение — UB, здесь
/// детерминированная обёртка; в штатном потоке сумма ограничена
/// `10 * 128` и переполнения не бывает.
fn commit(mouth: &mut Mouth, savg: i32, scount: i32) {
    mouth.sndavg = mouth.sndavg.wrapping_add(savg);
    mouth.sndcount = scount as Byte;
    if mouth.sndcount as i32 >= CAVGSAMPLES {
        mouth.mouthopen = (mouth.sndavg / CAVGSAMPLES) as Byte;
        mouth.sndavg = 0;
        mouth.sndcount = 0;
    }
}

/// Чистое ядро `SND_MoveMouth8` (s_mouth.c:59-105) без канала/источника:
/// `pdata` — область, вернувшаяся из `S_GetOutputData` (уже от позиции
/// и обрезанная по count). Случай `pdata == NULL` ядро не видит —
/// его отсекает обёртка [`snd_move_mouth8`].
pub fn move_mouth8(mouth: &mut Mouth, pdata: &[i8]) {
    let count = pdata.len();
    let mut i = 0usize;
    let mut scount = mouth.sndcount as i32;
    let mut savg: i32 = 0;

    while i < count && scount < CAVGSAMPLES {
        let raw = pdata[i];
        savg += (raw as i32).abs();
        i += STEP_BASE + ((raw as Byte) & 0x1F) as usize;
        scount += 1;
    }

    commit(mouth, savg, scount);
}

/// Чистое ядро `SND_MoveMouth16` (s_mouth.c:107-154). Шаг считается по
/// сдвинутому/клампнутому значению `(byte)data & 0x1F` — как в C.
pub fn move_mouth16(mouth: &mut Mouth, pdata: &[i16]) {
    let count = pdata.len();
    let mut i = 0usize;
    let mut scount = mouth.sndcount as i32;
    let mut savg: i32 = 0;

    while i < count && scount < CAVGSAMPLES {
        let data = downsample16(pdata[i]);
        savg += data.abs();
        i += STEP_BASE + ((data as Byte) & 0x1F) as usize;
        scount += 1;
    }

    commit(mouth, savg, scount);
}

/// Позиция выборки из `SND_MoveMouth*` (s_mouth.c:73-78 / 121-126):
/// sentence + есть currentWord → его `sample`; sentence без слова →
/// остаётся начальный `pos = 0` (НЕ pMixer!); обычный канал →
/// `pMixer.sample`. `double -> int` в C — усечение к нулю, как `as i32`
/// (для NaN/вне диапазона результат расходится с UB в C — недостижимо).
pub fn channel_output_pos<C: MouthChannel + ?Sized>(ch: &C) -> i32 {
    if ch.is_sentence() {
        ch.current_word_sample().map(|s| s as i32).unwrap_or(0)
    } else {
        ch.mixer_sample() as i32
    }
}

/// `SND_InitMouth` (s_mouth.c:25-41): только VOICE/STREAM и `entnum > 0`,
/// только при найденной сущности — полный сброс рта.
pub fn snd_init_mouth<E: MouthEntities + ?Sized>(
    entities: &mut E,
    entnum: i32,
    entchannel: i32,
) {
    if is_mouth_channel(entchannel) && entnum > 0 {
        if let Some(mouth) = entities.mouth_mut(entnum) {
            mouth.reset();
        }
    }
}

/// `SND_CloseMouth` (s_mouth.c:43-57): только VOICE/STREAM. Проверки
/// `entnum > 0` здесь НЕТ (в отличие от Init) — сущность ищется по
/// `ch->entnum` как есть; накопители не сбрасываются.
pub fn snd_close_mouth<E: MouthEntities + ?Sized, C: MouthChannel + ?Sized>(
    entities: &mut E,
    ch: &C,
) {
    if is_mouth_channel(ch.entchannel()) {
        if let Some(mouth) = entities.mouth_mut(ch.entnum()) {
            mouth.close();
        }
    }
}

/// `SND_MoveMouth8` (s_mouth.c:59-105) целиком: сущность по `ch->entnum`
/// (нет — выход до источника), позиция [`channel_output_pos`], данные
/// через `S_GetOutputData`-источник (`None` = `pdata == NULL` — выход,
/// рот не тронут). Проверки канала VOICE/STREAM в C нет — нет и здесь.
pub fn snd_move_mouth8<E: MouthEntities + ?Sized, C: MouthChannel + ?Sized, S: MouthSource8 + ?Sized>(
    entities: &mut E,
    ch: &C,
    source: &S,
    count: i32,
) {
    let Some(mouth) = entities.mouth_mut(ch.entnum()) else {
        return;
    };
    let pos = channel_output_pos(ch);
    let Some(pdata) = source.output_data(pos, count, ch.use_loop()) else {
        return;
    };
    move_mouth8(mouth, pdata);
}

/// `SND_MoveMouth16` (s_mouth.c:107-154) целиком; см. [`snd_move_mouth8`].
pub fn snd_move_mouth16<E: MouthEntities + ?Sized, C: MouthChannel + ?Sized, S: MouthSource16 + ?Sized>(
    entities: &mut E,
    ch: &C,
    source: &S,
    count: i32,
) {
    let Some(mouth) = entities.mouth_mut(ch.entnum()) else {
        return;
    };
    let pos = channel_output_pos(ch);
    let Some(pdata) = source.output_data(pos, count, ch.use_loop()) else {
        return;
    };
    move_mouth16(mouth, pdata);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::collections::HashMap;

    #[derive(Default)]
    struct Entities {
        mouths: HashMap<i32, Mouth>,
    }
    impl MouthEntities for Entities {
        fn mouth_mut(&mut self, entnum: i32) -> Option<&mut Mouth> {
            self.mouths.get_mut(&entnum)
        }
    }

    struct Channel {
        entnum: i32,
        entchannel: i32,
        is_sentence: bool,
        current_word_sample: Option<f64>,
        mixer_sample: f64,
        use_loop: bool,
    }
    impl Channel {
        fn new(entnum: i32, entchannel: i32) -> Self {
            Self {
                entnum,
                entchannel,
                is_sentence: false,
                current_word_sample: None,
                mixer_sample: 0.0,
                use_loop: false,
            }
        }
    }
    impl MouthChannel for Channel {
        fn entnum(&self) -> i32 {
            self.entnum
        }
        fn entchannel(&self) -> i32 {
            self.entchannel
        }
        fn is_sentence(&self) -> bool {
            self.is_sentence
        }
        fn current_word_sample(&self) -> Option<f64> {
            self.current_word_sample
        }
        fn mixer_sample(&self) -> f64 {
            self.mixer_sample
        }
        fn use_loop(&self) -> bool {
            self.use_loop
        }
    }

    /// Фейк `S_GetOutputData`: помнит pos, режет по count, None при count <= 0.
    struct Source8 {
        data: Vec<i8>,
        pos_seen: Cell<Option<i32>>,
    }
    impl MouthSource8 for Source8 {
        fn output_data(&self, pos: i32, count: i32, _use_loop: bool) -> Option<&[i8]> {
            self.pos_seen.set(Some(pos));
            if count <= 0 {
                return None;
            }
            let n = (count as usize).min(self.data.len());
            Some(&self.data[..n])
        }
    }

    fn mouth_with(mouthopen: u8, sndcount: u8, sndavg: i32) -> Mouth {
        Mouth {
            mouthopen,
            sndcount,
            sndavg,
        }
    }

    #[test]
    fn layout_matches_c_mouth_t() {
        // byte, byte, int (padding 2) -> size 8, align 4.
        assert_eq!(core::mem::size_of::<Mouth>(), 8);
        assert_eq!(core::mem::align_of::<Mouth>(), 4);
        assert_eq!(Mouth::default(), Mouth::new());
    }

    #[test]
    fn move8_full_flush_constant_sample() {
        // sample=10: abs=10, шаг 80+(10&31)=90; 10-й сэмпл на i=810.
        let mut m = Mouth::new();
        move_mouth8(&mut m, &vec![10i8; 2000]);
        assert_eq!(m.mouthopen, 10); // 100/10
        assert_eq!((m.sndcount, m.sndavg), (0, 0));
    }

    #[test]
    fn move8_silence_keeps_mouth_closed() {
        let mut m = mouth_with(55, 0, 0);
        move_mouth8(&mut m, &vec![0i8; 2000]);
        assert_eq!(m.mouthopen, 0); // всё равно пересчитался: 0/10
        assert_eq!((m.sndcount, m.sndavg), (0, 0));
    }

    #[test]
    fn move8_min_i8_does_not_overflow() {
        // abs(-128)=128 (в C int), шаг 80+((128)&31)=80; mouthopen=1280/10.
        let mut m = Mouth::new();
        move_mouth8(&mut m, &vec![-128i8; 2000]);
        assert_eq!(m.mouthopen, 128);
    }

    #[test]
    fn move8_step_uses_low5_bits_of_sample() {
        // -1 -> (255&31)=31 -> шаг 111: попадаем в data[111]=5, не data[80]=100.
        let mut data = vec![0i8; 112];
        data[0] = -1;
        data[80] = 100;
        data[111] = 5;
        let mut m = Mouth::new();
        move_mouth8(&mut m, &data);
        assert_eq!((m.sndcount, m.sndavg), (2, 6));
    }

    #[test]
    fn move8_partial_accumulates_across_calls() {
        // sample=20: шаг 100; длина 200 -> ровно 2 сэмпла за вызов.
        let data = vec![20i8; 200];
        let mut m = mouth_with(7, 0, 0);
        move_mouth8(&mut m, &data);
        assert_eq!(m.mouthopen, 7); // ещё не пересчитался
        assert_eq!((m.sndcount, m.sndavg), (2, 40));
        move_mouth8(&mut m, &data);
        assert_eq!(m.mouthopen, 7);
        assert_eq!((m.sndcount, m.sndavg), (4, 80));
    }

    #[test]
    fn move8_preset_full_count_flushes_without_sampling() {
        // sndcount уже >=10: цикл пуст, но commit всё равно пересчитывает рот.
        let mut m = mouth_with(0, 10, 100);
        move_mouth8(&mut m, &[127]);
        assert_eq!(m.mouthopen, 10);
        assert_eq!((m.sndcount, m.sndavg), (0, 0));
    }

    #[test]
    fn downsample16_clamps_then_arithmetic_shifts() {
        assert_eq!(downsample16(32767), 127); // clamp 32766 >> 8
        assert_eq!(downsample16(-32768), -128); // clamp -32767 >> 8
        assert_eq!(clamp16(-32768), -32767);
        assert_eq!(clamp16(32767), 0x7ffe);
        assert_eq!(downsample16(256), 1);
        assert_eq!(downsample16(-256), -1);
        assert_eq!(downsample16(255), 0);
        assert_eq!(downsample16(-1), -1);
    }

    #[test]
    fn move16_full_flush_max_sample() {
        // 32767 -> 127, шаг 80+(127&31)=111; mouthopen=1270/10.
        let mut m = Mouth::new();
        move_mouth16(&mut m, &vec![32767i16; 2000]);
        assert_eq!(m.mouthopen, 127);
        assert_eq!((m.sndcount, m.sndavg), (0, 0));
    }

    #[test]
    fn move16_full_flush_min_sample() {
        // -32768 -> clamp -32767 -> -128, abs=128, шаг 80; mouthopen=128.
        let mut m = Mouth::new();
        move_mouth16(&mut m, &vec![-32768i16; 2000]);
        assert_eq!(m.mouthopen, 128);
    }

    #[test]
    fn move16_step_uses_shifted_not_original_sample() {
        // 7936 = 0x1F00: сдвиг -> 31, шаг 111 (по оригиналу было бы 80+0).
        let mut data = vec![0i16; 112];
        data[0] = 7936; // |31|
        data[80] = 1000; // |3| при шаге 80 — ловушка
        data[111] = 256; // |1| при шаге 111
        let mut m = Mouth::new();
        move_mouth16(&mut m, &data);
        assert_eq!((m.sndcount, m.sndavg), (2, 32));
    }

    #[test]
    fn channel_output_pos_sentence_variants() {
        let mut ch = Channel::new(1, CHAN_VOICE);
        ch.mixer_sample = 999.9;
        assert_eq!(channel_output_pos(&ch), 999);

        ch.is_sentence = true;
        ch.current_word_sample = Some(1234.9);
        assert_eq!(channel_output_pos(&ch), 1234);

        // sentence без слова: pos остаётся 0, не pMixer.sample.
        ch.current_word_sample = None;
        assert_eq!(channel_output_pos(&ch), 0);

        // double->int — усечение к нулю и для отрицательных.
        ch.is_sentence = false;
        ch.mixer_sample = -5.7;
        assert_eq!(channel_output_pos(&ch), -5);
    }

    #[test]
    fn init_mouth_gates_channel_and_entnum() {
        let mut e = Entities::default();
        e.mouths.insert(3, mouth_with(9, 4, 40));

        snd_init_mouth(&mut e, 3, 0); // не VOICE/STREAM — нет
        assert_eq!(e.mouths[&3], mouth_with(9, 4, 40));

        snd_init_mouth(&mut e, 0, CHAN_VOICE); // entnum > 0 обязателен
        assert_eq!(e.mouths[&3], mouth_with(9, 4, 40));

        snd_init_mouth(&mut e, 3, CHAN_STREAM);
        assert_eq!(e.mouths[&3], Mouth::new());

        // отсутствующая сущность — просто выход.
        snd_init_mouth(&mut e, 99, CHAN_VOICE);
    }

    #[test]
    fn close_mouth_only_voice_stream_and_no_entnum_guard() {
        let mut e = Entities::default();
        e.mouths.insert(0, mouth_with(9, 4, 40));
        e.mouths.insert(5, mouth_with(9, 4, 40));

        // чужой канал — не закрывает, накопители целы в любом случае.
        snd_close_mouth(&mut e, &Channel::new(5, 1));
        assert_eq!(e.mouths[&5], mouth_with(9, 4, 40));

        snd_close_mouth(&mut e, &Channel::new(5, CHAN_VOICE));
        assert_eq!(e.mouths[&5], mouth_with(0, 4, 40));

        // entnum=0: в Close проверки >0 нет — сущность 0 закрывается.
        snd_close_mouth(&mut e, &Channel::new(0, CHAN_STREAM));
        assert_eq!(e.mouths[&0], mouth_with(0, 4, 40));
    }

    #[test]
    fn move8_wrapper_none_source_leaves_mouth_untouched() {
        // pdata==NULL в C: выход ДО коммита, даже предзаполненный
        // sndcount>=10 не пересчитывается.
        let mut e = Entities::default();
        e.mouths.insert(2, mouth_with(9, 10, 100));
        let src = Source8 {
            data: vec![10i8; 2000],
            pos_seen: Cell::new(None),
        };
        snd_move_mouth8(&mut e, &Channel::new(2, CHAN_VOICE), &src, 0);
        assert_eq!(e.mouths[&2], mouth_with(9, 10, 100));
    }

    #[test]
    fn move8_wrapper_missing_entity_skips_source_and_no_channel_check() {
        let mut e = Entities::default();
        e.mouths.insert(2, mouth_with(0, 0, 0));
        let src = Source8 {
            data: vec![10i8; 2000],
            pos_seen: Cell::new(None),
        };

        // сущности нет — источник даже не спрашиваем (как в C).
        snd_move_mouth8(&mut e, &Channel::new(77, CHAN_VOICE), &src, 500);
        assert_eq!(src.pos_seen.get(), None);

        // entchannel=0 (не VOICE/STREAM): MoveMouth в C канал не проверяет.
        snd_move_mouth8(&mut e, &Channel::new(2, 0), &src, 2000);
        assert_eq!(src.pos_seen.get(), Some(0));
        assert_eq!(e.mouths[&2].mouthopen, 10);
    }

    #[test]
    fn move8_wrapper_passes_sentence_pos_to_source() {
        let mut e = Entities::default();
        e.mouths.insert(2, mouth_with(0, 0, 0));
        let src = Source8 {
            data: vec![0i8; 16],
            pos_seen: Cell::new(None),
        };
        let mut ch = Channel::new(2, CHAN_VOICE);
        ch.is_sentence = true;
        ch.current_word_sample = Some(42.9);
        ch.mixer_sample = 1000.0;
        snd_move_mouth8(&mut e, &ch, &src, 16);
        assert_eq!(src.pos_seen.get(), Some(42));
    }
}
