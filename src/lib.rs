pub mod bmp;
pub mod crc;
pub mod png;

#[cfg(test)]
mod tests;

//TODO: maybe casting to u64 makes this not necessary? Should check endianness
pub fn pad_be<const N: usize>(slice: &[u8]) -> Result<[u8; N], &'static str> {
    if slice.len() > N {
        return Err("Input exceeds target size");
    }

    let mut padded_buf = [0u8; N];
    padded_buf[N - slice.len()..].copy_from_slice(slice);

    return Ok(padded_buf);
}

pub fn pad_le<const N: usize>(slice: &[u8]) -> Result<[u8; N], &'static str> {
    if slice.len() > N {
        return Err("Input exceeds target size");
    }

    let mut padded_buf = [0u8; N];
    padded_buf[..slice.len()].copy_from_slice(slice);

    return Ok(padded_buf);
}

pub enum ColorComposition {
    RGB8,
    BGR8,
    RGBA8,
    ABGR8,
    RGB16,
    BGR16,
    RGBA16,
    ABGR16,
    RGBAPacked(u64, u64, u64, u64),
    ABGRPacked(u64, u64, u64, u64)
}

#[derive(PartialEq, Debug, Copy, Clone)]
#[allow(dead_code)]
pub struct Pixel {
    r: u64,
    g: u64,
    b: u64,
    a: u64,
}

type MaybePixel = Result<Pixel, &'static str>;

impl Pixel {
    pub fn from_int(value: u64, composition: ColorComposition) -> MaybePixel {
        let (r, g, b, a) = match composition {
            ColorComposition::RGB8 => {
                Pixel::parse_int(value, 8, true, false)
            },
            ColorComposition::BGR8 => {
                Pixel::parse_int(value, 8, true, true)
            },
            ColorComposition::RGBA8 => {
                Pixel::parse_int(value, 8, false, false)
            },
            ColorComposition::ABGR8 => {
                Pixel::parse_int(value, 8, false, true)
            },
            ColorComposition::RGB16 => {
                Pixel::parse_int(value, 16, true, false)
            },
            ColorComposition::BGR16 => {
                Pixel::parse_int(value, 16, true, true)
            },
            ColorComposition::RGBA16 => {
                Pixel::parse_int(value, 16, false, false)
            },
            ColorComposition::ABGR16 => {
                Pixel::parse_int(value, 16, false, true)
            },
            ColorComposition::RGBAPacked(r_bits, g_bits, b_bits, a_bits) => {
                Pixel::parse_int_packed(value, r_bits, g_bits, b_bits, a_bits, false)?
            },
            ColorComposition::ABGRPacked(a_bits, b_bits, g_bits, r_bits) => {
                Pixel::parse_int_packed(value, a_bits, b_bits, g_bits, r_bits, true)?
            },
        };

        return Ok(Self {
            r: r,
            g: g,
            b: b,
            a: a,
        });
    }

    fn parse_int(
        value: u64,
        bits_per_ch: u64,
        implicit_alpha: bool,
        is_abgr: bool,
    ) -> (u64, u64, u64, u64) {
        let right_offset = if implicit_alpha && !is_abgr { 0 } else { bits_per_ch };

        let ch1 = if implicit_alpha && is_abgr {
            0xFFFF >> (16 - bits_per_ch)
        } else {
            let shift = bits_per_ch * 2 + right_offset;
            (value & (((1 << bits_per_ch) - 1) << shift)) >> shift
        };
        let ch2 = {
            let shift = bits_per_ch + right_offset;
            (value & (((1 << bits_per_ch) - 1) << shift)) >> shift
        };
        let ch3 = (value & (((1 << bits_per_ch) - 1) << right_offset)) >> right_offset;
        let ch4 = if implicit_alpha && !is_abgr {
            0xFFFF >> (16 - bits_per_ch)
        } else {
            let a_mask = (1 << bits_per_ch) - 1;
            value & a_mask
        };

        return if is_abgr {
            (ch4, ch3, ch2, ch1)
        } else {
            (ch1, ch2, ch3, ch4)
        };
    }

    fn parse_int_packed(
        value: u64,
        ch1_bits: u64,
        ch2_bits: u64,
        ch3_bits: u64,
        ch4_bits: u64,
        is_abgr: bool,
    ) -> Result<(u64, u64, u64, u64), &'static str> {
        if ch1_bits + ch2_bits + ch3_bits + ch4_bits != 16 {
            return Err("Packed pixel representations must be exactly 16 bits in size");
        }

        let ch1 = if ch1_bits == 0 && is_abgr {
            0xFF
        } else {
            let shift = ch2_bits + ch3_bits + ch4_bits;
            let raw_value = (value & (((1 << ch1_bits) - 1) << shift)) >> shift;
            raw_value * 8 / ch1_bits
        };
        let ch2 = {
            let shift = ch3_bits + ch4_bits;
            let raw_value = (value & (((1 << ch2_bits) - 1) << shift)) >> shift;
            raw_value * 8 / ch2_bits
        };
        let ch3 = {
            let raw_value = (value & (((1 << ch3_bits) - 1) << ch4_bits)) >> ch4_bits;
            raw_value * 8 / ch3_bits
        };
        let ch4 = if ch1_bits == 0 && !is_abgr {
            0xFF
        } else {
            let raw_value = value & ((1 << ch4_bits) - 1);
            raw_value * 8 / ch4_bits
        };

        return if is_abgr {
            Ok((ch4, ch3, ch2, ch1))
        } else {
            Ok((ch1, ch2, ch3, ch4))
        };
    }
}
