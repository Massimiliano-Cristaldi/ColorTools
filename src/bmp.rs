use crate::{ChSize, ColorComposition, Pixel, pad_be};

const FILE_HEADER_SIZE: usize = 14;
const MIN_DIB_HEADER_SIZE: usize = 40;

#[derive(Debug)]
pub struct Metadata {
    pub header_size: usize,
    pub px_data_offset: usize,
    pub px_data_size: usize,
    pub bits_ppx: usize,
    pub width: usize,
    pub height: usize,
    pub is_top_down: bool,
    pub compression: Compression,
}

#[derive(Debug)]
pub enum Compression {
    None = 0,
    RLE8 = 1,
    RLE4 = 2,
    Bitfields = 3,
    PNG = 4,
    JPEG = 5,
    AlphaBitfields = 6,
    CMYK = 11,
    CMYKRLE8 = 12,
    CMYKRLE4 = 13,
}

impl TryFrom<u32> for Compression {
    type Error = &'static str;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::None),
            1 => Ok(Self::RLE8),
            2 => Ok(Self::RLE4),
            3 => Ok(Self::Bitfields),
            4 => Ok(Self::PNG),
            5 => Ok(Self::JPEG),
            6 => Ok(Self::AlphaBitfields),
            11 => Ok(Self::CMYK),
            12 => Ok(Self::CMYKRLE8),
            13 => Ok(Self::CMYKRLE4),
            _ => Err("Unsupported compression value"),
        }
    }
}

impl Metadata {
    fn from_buf(buf: &Vec<u8>) -> Result<Metadata, &'static str> {
        if buf.len() < FILE_HEADER_SIZE + MIN_DIB_HEADER_SIZE {
            return Err("Malformed header (too small)");
        }

        let offset = if let Ok(slice) = buf[10..14].try_into() {
            u32::from_le_bytes(slice) as usize
        } else {
            return Err("Failed to parse pixel data offset");
        };

        if offset > buf.len() {
            return Err("Starting pixel data offset is out of bounds");
        }

        let dib_header_size = if let Ok(slice) = buf[14..18].try_into() {
            u32::from_le_bytes(slice) as usize
        } else {
            return Err("Failed to parse dib header size");
        };

        let buf_size = buf.len() - FILE_HEADER_SIZE - dib_header_size;
        let bits_ppx: usize;
        let width: usize;
        let actual_height: i32;
        let compression: Compression;

        //TODO: check width and height > 0
        match dib_header_size {
            12 => {
                if let Ok(slice) = buf[18..20].try_into() {
                    width = i16::from_le_bytes(slice) as usize;
                } else {
                    return Err("Failed to parse image width");
                }

                if let Ok(slice) = buf[20..22].try_into() {
                    actual_height = i16::from_le_bytes(slice) as i32;
                } else {
                    return Err("Failed to parse image width");
                }

                if let Ok(slice) = buf[24..26].try_into() {
                    bits_ppx = u16::from_le_bytes(slice) as usize;
                } else {
                    return Err("Failed to parse bit count");
                };

                compression = Compression::None;
            }
            40 | 108 | 124 => {
                if let Ok(slice) = buf[18..22].try_into() {
                    width = i32::from_le_bytes(slice) as usize;
                } else {
                    return Err("Failed to parse image width");
                }

                if let Ok(slice) = buf[22..26].try_into() {
                    actual_height = i32::from_le_bytes(slice);
                } else {
                    return Err("Failed to parse image width");
                }

                if let Ok(slice) = buf[28..30].try_into() {
                    bits_ppx = u16::from_le_bytes(slice) as usize;
                } else {
                    return Err("Failed to parse bit count");
                };

                if let Ok(slice) = buf[30..34].try_into() {
                    match Compression::try_from(u32::from_le_bytes(slice)) {
                        Ok(compression_type) => compression = compression_type,
                        Err(err)             => return Err(err),
                    }
                } else {
                    return Err("Failed to parse image width");
                }
            }
            _ => return Err("Unsupported DIB header size"),
        };

        if bits_ppx % 8 != 0 {
            return Err("Non byte-aligned pixel arrays are not supported");
        }

        return Ok(Metadata {
            header_size: FILE_HEADER_SIZE + dib_header_size,
            px_data_offset: offset,
            px_data_size: buf_size,
            bits_ppx: bits_ppx,
            width: width,
            height: actual_height.unsigned_abs() as usize,
            is_top_down: actual_height < 0,
            compression: compression
        });
    }
}

pub struct Decoder {
    pub buf: Vec<u8>,
    pub metadata: Metadata,
}

type MaybePixelArray<T> = Result<Vec<Pixel<T>>, &'static str>;

impl Decoder {
    //TODO: maybe use a slice here instead of vec?
    pub fn from_buf(buf: Vec<u8>) -> Result<Self, &'static str> {
        let metadata = Metadata::from_buf(&buf)?;
        
        return Ok(Self {
            buf,
            metadata: metadata,
        });
    }

    //TODO: This shouldn't be public
    pub fn get_pixel_array<T: ChSize>(&self) -> MaybePixelArray<T> {
        return match self.metadata.compression {
            Compression::None => self.read_rgb_stream(),
            _ => unimplemented!()
        }
    }

    fn read_rgb_stream<T: ChSize>(&self) -> MaybePixelArray<T> {
        let row_stride = ((self.metadata.width * self.metadata.bits_ppx + 7) / 8 + 3) & !3;

        if self.buf.len() != self.metadata.header_size + row_stride * self.metadata.height {
            return Err("Buffer does not match expected size");
        }

        let mut pixel_buf = Vec::<Pixel<T>>::with_capacity(self.metadata.width * self.metadata.height);
        let bytes_ppx = self.metadata.bits_ppx / 8;
        
        let mut row_idx = if self.metadata.is_top_down { 0 } else { self.metadata.height - 1 };
        let mut col_idx = 0;
        
        loop {
            let offset = self.metadata.px_data_offset + row_idx * row_stride + col_idx * bytes_ppx;
            
            let slice = pad_be::<8>(&self.buf[offset..offset + bytes_ppx])?;
            let pixel = Pixel::from_int(u64::from_be_bytes(slice), ColorComposition::BGR)?;
            pixel_buf.push(pixel);

            col_idx = (col_idx + 1) % (self.metadata.width);

            if col_idx == 0 {
                if self.metadata.is_top_down {
                    row_idx += 1;

                    if row_idx >= self.metadata.height {
                        break;
                    }
                } else {
                    if row_idx == 0 {
                        break;
                    }

                    row_idx -= 1;
                }
            }
        }

        return Ok(pixel_buf);
    }
}
