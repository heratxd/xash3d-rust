// =====================================================================
// Image_Quantize (img_quant.c): нейросетевой квантизатор Dekker.
// Порт на срезы: initnet/learn/unbiasnet/inxbuild/inxsearch/contest/
// altersingle/alterneigh -> quantize_bytes(pixels,bpp) -> (palette768, indices)
// =====================================================================

const NETSIZE: usize = 256;
const PRIME1: usize = 499;
const PRIME2: usize = 491;
const PRIME3: usize = 487;
const PRIME4: usize = 503;
const MAXNETPOS: usize = NETSIZE - 1;
const NETBIASSHIFT: i32 = 4;
const NCYCLES: i32 = 100;
const INTBIASSHIFT: i32 = 16;
const INTBIAS: i32 = 1 << 16;
const GAMMASHIFT: i32 = 10;
#[allow(dead_code)]
const GAMMA: i32 = 1 << 10; // gamma=1024 в C, используется через BETAGAMMA
const BETASHIFT: i32 = 10;
const BETA: i32 = INTBIAS >> BETASHIFT;
const BETAGAMMA: i32 = INTBIAS << (GAMMASHIFT - BETASHIFT);
const INITRAD: usize = NETSIZE >> 3;
const RADIUSBIASSHIFT: i32 = 6;
const RADIUSBIAS: i32 = 1 << RADIUSBIASSHIFT;
const INITRADIUS: i32 = (INITRAD as i32) * RADIUSBIAS;
const RADIUSDEC: i32 = 30;
const ALPHABIASSHIFT: i32 = 10;
const INITALPHA: i32 = 1 << ALPHABIASSHIFT;
const RADBIASSHIFT: i32 = 8;
const RADBIASV: i32 = 1 << RADBIASSHIFT;
const ALPHARADBSHIFT: i32 = ALPHABIASSHIFT + RADBIASSHIFT;
const ALPHARADBIAS: i32 = 1 << ALPHARADBSHIFT;

struct QuantNet {
    network: [[i32; 4]; NETSIZE],
    netindex: [i32; 256],
    bias: [i32; NETSIZE],
    freq: [i32; NETSIZE],
    radpower: [i32; INITRAD],
    alphadec: i32,
}

impl QuantNet {
    fn new() -> Self {
        QuantNet {
            network: [[0; 4]; NETSIZE],
            netindex: [0; 256],
            bias: [0; NETSIZE],
            freq: [0; NETSIZE],
            radpower: [0; INITRAD],
            alphadec: 0,
        }
    }

    fn initnet(&mut self, sample: i32) {
        let _ = sample;
        for i in 0..NETSIZE {
            let v = ((i as i32) << (NETBIASSHIFT + 8)) / NETSIZE as i32;
            self.network[i] = [v, v, v, 0];
            self.freq[i] = INTBIAS / NETSIZE as i32;
            self.bias[i] = 0;
        }
    }

    fn unbiasnet(&mut self) {
        for i in 0..NETSIZE {
            for j in 0..3 {
                let mut temp = (self.network[i][j] + (1u32 << (NETBIASSHIFT - 1)) as i32) >> NETBIASSHIFT;
                if temp > 255 { temp = 255; }
                self.network[i][j] = temp;
            }
            self.network[i][3] = i as i32;
        }
    }

    fn inxbuild(&mut self) {
        let mut previouscol: i32 = 0;
        let mut startpos: i32 = 0;
        for i in 0..NETSIZE {
            let mut smallpos = i;
            let mut smallval = self.network[i][1];
            for j in (i + 1)..NETSIZE {
                if self.network[j][1] < smallval {
                    smallpos = j;
                    smallval = self.network[j][1];
                }
            }
            if i != smallpos {
                self.network.swap(i, smallpos);
            }
            if smallval != previouscol {
                self.netindex[previouscol as usize] = (startpos + i as i32) >> 1;
                let mut j = previouscol + 1;
                while j < smallval {
                    self.netindex[j as usize] = i as i32;
                    j += 1;
                }
                previouscol = smallval;
                startpos = i as i32;
            }
        }
        self.netindex[previouscol as usize] = (startpos + MAXNETPOS as i32) >> 1;
        let mut j = previouscol + 1;
        while j < 256 {
            self.netindex[j as usize] = MAXNETPOS as i32;
            j += 1;
        }
    }

    fn inxsearch(&self, r: i32, g: i32, b: i32) -> i32 {
        let mut bestd: i32 = 1000;
        let mut best: i32 = -1;
        let mut i: i32 = self.netindex[g as usize & 0xFF];
        let mut j: i32 = i - 1;
        while i < NETSIZE as i32 || j >= 0 {
            if i < NETSIZE as i32 {
                let p = self.network[i as usize];
                let mut dist = p[1] - g;
                if dist >= bestd {
                    i = NETSIZE as i32;
                } else {
                    i += 1;
                    if dist < 0 { dist = -dist; }
                    let mut a = p[2] - b;
                    if a < 0 { a = -a; }
                    dist += a;
                    if dist < bestd {
                        a = p[0] - r;
                        if a < 0 { a = -a; }
                        dist += a;
                        if dist < bestd {
                            bestd = dist;
                            best = p[3];
                        }
                    }
                }
            }
            if j >= 0 {
                let p = self.network[j as usize];
                let mut dist = g - p[1];
                if dist >= bestd {
                    j = -1;
                } else {
                    j -= 1;
                    if dist < 0 { dist = -dist; }
                    let mut a = p[2] - b;
                    if a < 0 { a = -a; }
                    dist += a;
                    if dist < bestd {
                        a = p[0] - r;
                        if a < 0 { a = -a; }
                        dist += a;
                        if dist < bestd {
                            bestd = dist;
                            best = p[3];
                        }
                    }
                }
            }
        }
        best
    }

    fn contest(&mut self, r: i32, g: i32, b: i32) -> usize {
        let mut bestpos: i32 = -1;
        let mut bestbiaspos: i32 = -1;
        let mut bestd: i32 = i32::MAX;
        let mut bestbiasd: i32 = bestd;
        for i in 0..NETSIZE {
            let n = self.network[i];
            let mut dist = (n[2] - b).abs();
            dist += (n[1] - g).abs();
            dist += (n[0] - r).abs();
            if dist < bestd { bestd = dist; bestpos = i as i32; }
            let biasdist = dist - (self.bias[i] >> (INTBIASSHIFT - NETBIASSHIFT));
            if biasdist < bestbiasd { bestbiasd = biasdist; bestbiaspos = i as i32; }
            let betafreq = self.freq[i] >> BETASHIFT;
            self.freq[i] -= betafreq;
            self.bias[i] += betafreq << GAMMASHIFT;
        }
        if bestpos >= 0 {
            self.freq[bestpos as usize] += BETA;
            self.bias[bestpos as usize] -= BETAGAMMA;
        }
        bestbiaspos.max(0) as usize
    }

    fn altersingle(&mut self, alpha: i32, i: usize, r: i32, g: i32, b: i32) {
        let n = &mut self.network[i];
        n[0] -= (alpha * (n[0] - r)) / INITALPHA;
        n[1] -= (alpha * (n[1] - g)) / INITALPHA;
        n[2] -= (alpha * (n[2] - b)) / INITALPHA;
    }

    fn alterneigh(&mut self, rad: i32, i: usize, r: i32, g: i32, b: i32) {
        let mut lo = i as i32 - rad;
        if lo < -1 { lo = -1; }
        let mut hi = i as i32 + rad;
        if hi > NETSIZE as i32 { hi = NETSIZE as i32; }
        let mut j = i as i32 + 1;
        let mut k = i as i32 - 1;
        let mut q = 0usize;
        while j < hi || k > lo {
            q += 1;
            let a = if q - 1 < self.radpower.len() { self.radpower[q - 1] } else { 0 };
            if j < hi {
                let p = &mut self.network[j as usize];
                p[0] -= (a * (p[0] - r)) / ALPHARADBIAS;
                p[1] -= (a * (p[1] - g)) / ALPHARADBIAS;
                p[2] -= (a * (p[2] - b)) / ALPHARADBIAS;
                j += 1;
            }
            if k > lo {
                let p = &mut self.network[k as usize];
                p[0] -= (a * (p[0] - r)) / ALPHARADBIAS;
                p[1] -= (a * (p[1] - g)) / ALPHARADBIAS;
                p[2] -= (a * (p[2] - b)) / ALPHARADBIAS;
                k -= 1;
            }
        }
    }

    fn learn(&mut self, pic: &[u8], bpp: usize, samplefac: i32) {
        self.alphadec = 30 + ((samplefac - 1) / 3);
        let lengthcount = pic.len() as i32;
        if lengthcount == 0 || bpp == 0 { return; }
        let samplepixels = lengthcount / ((bpp as i32) * samplefac);
        if samplepixels <= 0 { return; }
        let delta = (samplepixels / NCYCLES).max(1);
        let mut alpha = INITALPHA;
        let mut radius = INITRADIUS;
        let mut rad = radius >> RADIUSBIASSHIFT;
        if rad <= 1 { rad = 0; }
        for i in 0..(rad as usize).min(self.radpower.len()) {
            let ii = i as i32;
            self.radpower[i] = alpha * (((rad * rad - ii * ii) * RADBIASV) / (rad * rad));
        }
        let step: i32 = if lengthcount % PRIME1 as i32 != 0 {
            bpp as i32 * PRIME1 as i32
        } else if lengthcount % PRIME2 as i32 != 0 {
            bpp as i32 * PRIME2 as i32
        } else if lengthcount % PRIME3 as i32 != 0 {
            bpp as i32 * PRIME3 as i32
        } else {
            bpp as i32 * PRIME4 as i32
        };
        let mut p: i32 = 0;
        let mut i: i32 = 0;
        while i < samplepixels {
            let pu = p as usize;
            let r = (pic[pu] as i32) << NETBIASSHIFT;
            let g = (pic[pu + 1] as i32) << NETBIASSHIFT;
            let b = (pic[pu + 2] as i32) << NETBIASSHIFT;
            let j = self.contest(r, g, b);
            self.altersingle(alpha, j, r, g, b);
            if rad != 0 { self.alterneigh(rad, j, r, g, b); }
            p += step;
            while p >= lengthcount { p -= lengthcount; } // C: один раз; при step>len нужен wrap (tiny images)
            i += 1;
            if i % delta == 0 {
                alpha -= alpha / self.alphadec;
                radius -= radius / RADIUSDEC;
                rad = radius >> RADIUSBIASSHIFT;
                if rad <= 1 { rad = 0; }
                if rad > 0 && rad * rad != 0 {
                    for jj in 0..(rad as usize).min(self.radpower.len()) {
                        let jjj = jj as i32;
                        self.radpower[jj] = alpha * (((rad * rad - jjj * jjj) * RADBIASV) / (rad * rad));
                    }
                }
            }
        }
    }
}

/// Квантизация пикселей (3 или 4 канала, alpha игнорируется как в C) ->
/// (палитра 768 RGB, индексы по одному на пиксель).
pub fn quantize_bytes(pixels: &[u8], width: word, height: word, bpp: usize) -> Option<(Vec<u8>, Vec<u8>)> {
    if bpp != 3 && bpp != 4 { return None; }
    let npix = width as usize * height as usize;
    if npix == 0 || pixels.len() < npix * bpp { return None; }
    let mut net = QuantNet::new();
    net.initnet(10);
    net.learn(&pixels[..npix * bpp], bpp, 10);
    net.unbiasnet();
    let mut palette = vec![0u8; NETSIZE * 3];
    for i in 0..NETSIZE {
        palette[i * 3] = net.network[i][0] as u8;
        palette[i * 3 + 1] = net.network[i][1] as u8;
        palette[i * 3 + 2] = net.network[i][2] as u8;
    }
    net.inxbuild();
    let mut indices = vec![0u8; npix];
    for i in 0..npix {
        let idx = net.inxsearch(
            pixels[i * bpp] as i32,
            pixels[i * bpp + 1] as i32,
            pixels[i * bpp + 2] as i32,
        );
        indices[i] = idx.clamp(0, 255) as u8;
    }
    Some((palette, indices))
}

/// C: `rgbdata_t *Image_Quantize( rgbdata_t *pic );` (img_quant.c:436-478)
pub fn Image_Quantize(pic: *mut rgbdata_t) -> *mut rgbdata_t {
    let _g = img_lock();
    if pic.is_null() { return pic; }
    let p = unsafe { &mut *pic };
    if p.r#type == PF_INDEXED_24 || p.r#type == PF_INDEXED_32 { return pic; }
    if p.buffer.is_null() { return pic; }
    let bpp = pf_bpp(p.r#type);
    if bpp == 0 { return pic; }
    let npix = p.width as usize * p.height as usize;
    let in_len = npix * bpp;
    if p.size < in_len { return pic; }
    let input: Vec<u8> = unsafe { slice_from_raw(p.buffer, in_len) }.to_vec();
    // Image_CopyParms в C ставит image.bpp/ptr; глобал здесь обновляем аналогично.
    {
        let st = img_mut();
        let src = p.clone();
        copy_parms_state(st, &src);
        st.size = npix;
        st.bpp = bpp as c_int;
        st.ptr = 0;
        st.tempbuffer = mem_realloc(st.tempbuffer, npix);
    }
    let (palette, indices) = match quantize_bytes(&input, p.width, p.height, bpp) {
        Some(v) => v,
        None => return pic,
    };
    let old_buf = p.buffer;
    let old_pal = p.palette;
    p.palette = alloc_from_slice(&palette);
    p.buffer = alloc_from_slice(&indices);
    if !old_pal.is_null() { mem_free(old_pal); }
    if !old_buf.is_null() { mem_free(old_buf); }
    p.r#type = PF_INDEXED_24;
    p.size = npix;
    {
        let st = img_mut();
        if !st.tempbuffer.is_null() {
            let t = st.tempbuffer;
            unsafe {
                let dst = slice_mut_from_raw(t, npix);
                dst.copy_from_slice(&indices);
            }
        }
    }
    pic
}
