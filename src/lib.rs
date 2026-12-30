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
    RGB,
    BGR,
    RGBA,
    ABGR
}

pub trait ChSize: Copy {
    fn from_u16(value: u16) -> Self;
    fn from_u64(value: u64) -> Self;
}

impl ChSize for u8 {
    fn from_u16(value: u16) -> Self {
        return value as u8;
    }

    fn from_u64(value: u64) -> Self {
        return value as u8;
    }
}

impl ChSize for u16 {
    fn from_u16(value: u16) -> Self {
        return value as u16;
    }

    fn from_u64(value: u64) -> Self {
        return value as u16;
    }
}

#[repr(C)]
#[derive(PartialEq, Debug, Copy, Clone)]
#[allow(dead_code)]
pub struct Pixel<T: ChSize> {
    r: T,
    g: T,
    b: T,
    a: T,
}

type MaybePixel<T> = Result<Pixel<T>, &'static str>;

impl<T: ChSize> Pixel<T> {
    pub fn array_to_bytes(pixel_array: &[Self]) -> Vec<u8> {
        let _out_buf = Vec::<u8>::with_capacity(pixel_array.len());

        todo!()
    }
}

impl<T: ChSize> Pixel<T> {
    pub fn from_int(value: u64, composition: ColorComposition) -> MaybePixel<T> {
        let (r, g, b, a) = match composition {
            ColorComposition::RGB => {
                Pixel::parse_int(value, true, false)
            },
            ColorComposition::BGR => {
                Pixel::parse_int(value, true, true)
            },
            ColorComposition::RGBA => {
                Pixel::parse_int(value, false, false)
            },
            ColorComposition::ABGR => {
                Pixel::parse_int(value, false, true)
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
        implicit_alpha: bool,
        is_abgr: bool,
    ) -> (T, T, T, T) {
        let bits_per_ch = size_of::<T>() * 8;
        let right_offset = if implicit_alpha && !is_abgr { 0 } else { bits_per_ch };

        let ch1 = if implicit_alpha && is_abgr {
            T::from_u64(0xFFFF >> (16 - bits_per_ch))
        } else {
            let shift = bits_per_ch * 2 + right_offset;
            T::from_u64((value & (((1 << bits_per_ch) - 1) << shift)) >> shift)
        };
        let ch2 = {
            let shift = bits_per_ch + right_offset;
            T::from_u64((value & (((1 << bits_per_ch) - 1) << shift)) >> shift)
        };
        let ch3 = T::from_u64((value & (((1 << bits_per_ch) - 1) << right_offset)) >> right_offset);
        let ch4 = if implicit_alpha && !is_abgr {
            T::from_u64(0xFFFF >> (16 - bits_per_ch))
        } else {
            let a_mask = (1 << bits_per_ch) - 1;
            T::from_u64(value & a_mask)
        };

        return if is_abgr {
            (ch4, ch3, ch2, ch1)
        } else {
            (ch1, ch2, ch3, ch4)
        };
    }

    pub fn parse_int_packed(
        value: u16,
        ch1_bits: u16,
        ch2_bits: u16,
        ch3_bits: u16,
        ch4_bits: u16,
        is_abgr: bool,
    ) -> MaybePixel<T> {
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
            Ok(Pixel {
                r: T::from_u16(ch1),
                g: T::from_u16(ch2),
                b: T::from_u16(ch3),
                a: T::from_u16(ch4),
            })
        } else {
            Ok(Pixel {
                r: T::from_u16(ch4),
                g: T::from_u16(ch3),
                b: T::from_u16(ch2),
                a: T::from_u16(ch1),
            })
        };
    }

    //We always pad to 8 bytes to avoid messing with lifetimes
    //It's stack memory so whatever we Gucci
    pub fn to_bytes(&self) -> [u8; 8] {
        let buf: [u8; 8] = [0; 8];

        return buf;
    }
}