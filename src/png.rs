use crate::{ChSize, Pixel};
use crate::crc::check_crc;
use core::{fmt, panic};

const HEADER: [u8; 8] = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
const MIN_IMG_SIZE: usize = 67;
const MIN_CHUNK_SIZE: usize = 12;
const IHDR_SIZE: usize = 13;

#[derive(Debug, Copy, Clone)]
enum Filter {
    None  = 0,
    Sub   = 1,
    Up    = 2,
    Avg   = 3,
    Paeth = 4
}

//TODO: return clean value (modulo 256 as signed integer or something like that)
impl Filter {
    fn sub(x: u8, a: u8) -> u8 {
        return x - a;
    }
    
    fn up(x: u8, b: u8) -> u8 {
        return x - b;
    }

    fn avg(x: u8, a: u8, b: u8) -> u8 {
        return x - ((a as f32 + b as f32) / 2.) as u8;
    }

    fn paeth(x: u8, a: u8, b: u8, c: u8) -> u8 {
        let p = a + b - c;
        let pa = i16::abs(p as i16 - a as i16) as u8;
        let pb = i16::abs(p as i16 - b as i16) as u8;
        let pc = i16::abs(p as i16 - c as i16) as u8;
        let predictor = if pa <= pb && pa <= pc {
            a
        } else if pb <= pc {
            b
        } else {
            c
        };
        return x - predictor;
    }
}

//TODO: maybe add is_filtered?
#[derive(Debug)]
pub struct Metadata {
    pub width: usize,
    pub height: usize,
    pub bit_depth: u8,
    pub color_type: ColorType,
    pub is_interlaced: bool,
}

impl Metadata {
    fn from_buf(buf: &[u8; IHDR_SIZE]) -> Result<Self, &'static str> {
        let bit_depth = u8::from_be(buf[8]);
        let color_type = match u8::from_be(buf[9]) {
            0 => ColorType::Greyscale,
            2 => ColorType::Truecolor,
            3 => ColorType::Indexed,
            4 => ColorType::AlphaGreyscale,
            6 => ColorType::AlphaTruecolor,
            _ => return Err("Unsupported color type value"),
        };

        if [1, 2, 4].contains(&bit_depth)
            && ![ColorType::Greyscale, ColorType::Indexed].contains(&color_type)
        {
            return Err(
                "Bit depth 1, 2 and 4 are only allowed for greyscale and indexed image types",
            );
        } else if ![1, 2, 4, 8, 16].contains(&bit_depth) {
            return Err("Invalid bit depth");
        }

        let width = u32::from_be_bytes(buf[..4].try_into().unwrap()) as usize;
        let height = u32::from_be_bytes(buf[4..8].try_into().unwrap()) as usize;
        let is_interlaced = buf[12] == 1;

        return Ok(Metadata {
            width: width,
            height: height,
            bit_depth: bit_depth,
            color_type: color_type,
            is_interlaced: is_interlaced,
        });
    }
}

#[derive(Debug, PartialEq)]
pub enum ColorType {
    Greyscale = 0,
    Truecolor = 2,
    Indexed = 3,
    AlphaGreyscale = 4,
    AlphaTruecolor = 6,
}

#[derive(Debug, PartialEq, Copy, Clone)]
pub enum ChunkType {
    IHDR,
    PLTE,
    IDAT,
    IEND,
    Unknown,
}

impl fmt::Display for ChunkType {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{:?}", self)
    }
}

//TODO: critical, private and safe to copy can be skipped, maybe turn ChunkType into
//an enum of tuple structs and remove this? Have to mess with lifetimes though
pub struct ChunkInfo {
    pub chunk_type: ChunkType,
    pub data_len: u32,
    pub critical: bool,
    pub private: bool,
    pub safe_to_copy: bool,
}

impl ChunkInfo {
    pub fn from_slice(slice: [u8; 8]) -> Self {
        let data_len = u32::from_be_bytes(slice[..4].try_into().unwrap());

        let chunk_type = match &slice[4..8] {
            bytes if bytes.eq_ignore_ascii_case(b"IHDR") => ChunkType::IHDR,
            bytes if bytes.eq_ignore_ascii_case(b"PLTE") => ChunkType::PLTE,
            bytes if bytes.eq_ignore_ascii_case(b"IDAT") => ChunkType::IDAT,
            bytes if bytes.eq_ignore_ascii_case(b"IEND") => ChunkType::IEND,
            bytes if bytes.is_ascii() => ChunkType::Unknown,
            _ => panic!("Chunk name is not valid ascii"),
        };

        let mask = 1 << 5;
        let critical = slice[4] & mask == 0;

        if critical && chunk_type == ChunkType::Unknown {
            panic!("Unknown critical chunk");
        }

        if slice[6] & mask != 0 {
            panic!("Use of reserved bit");
        }

        let private = slice[5] & mask != 0;
        let safe_to_copy = slice[7] & mask != 0;

        return ChunkInfo {
            chunk_type: chunk_type,
            data_len,
            critical: critical,
            private: private,
            safe_to_copy: safe_to_copy,
        };
    }
}

#[allow(dead_code)]
pub struct Encoder<T: ChSize> {
    pixel_array: Vec<Pixel<T>>,
    width: usize,
    height: usize,
}

impl<T: ChSize> Encoder<T> {
    //TODO: maybe we skip the pixel structs altogether and work with raw buffers all the way?
    pub fn from_pixel_array(
        pixel_array: Vec<Pixel<T>>,
        width: usize,
        height: usize,
    ) -> Result<Self, &'static str> {
        if pixel_array.len() == 0 {
            return Err("Input array must not be empty");
        } else if pixel_array.len() % width != 0 {
            return Err("Length of pixel array must be a multiple of width");
        }
        
        return Ok(Encoder {
            pixel_array: pixel_array,
            width: width,
            height: height,
        });
    }

    pub fn encode(&mut self, use_filtering: bool) -> Result<Vec<u8>, &'static str> {
        //TODO: apply alpha compression where possible
        let mut out_buf = Pixel::array_to_bytes(&self.pixel_array);
        
        if use_filtering {
            self.apply_filters(&mut out_buf);
        }

        todo!()
    }

    //TODO: handle alpha compression here
    fn apply_filters(&mut self, mut out_buf: &mut Vec<u8>) -> () {
        let mut arena = Vec::<u8>::with_capacity(size_of::<Pixel<T>>() * self.width * 4);
        let mut row_idx = 0;
        
        while row_idx < self.height {
            let col_idx = row_idx * self.width;
            let prev_row = if row_idx > 0 {
                let prev_col_idx = (row_idx - 1) * self.width;
                Some(&self.pixel_array[prev_col_idx..prev_col_idx + self.width])
            } else {
                None
            };
            let curr_row = &self.pixel_array[col_idx..col_idx + self.width];
            self.filter_row(row_idx, curr_row, prev_row, &mut arena, &mut out_buf);

            row_idx += 1;
        }
    }

    fn filter_row(
        &self,
        row_idx: usize,
        curr_row: &[Pixel<T>],
        prev_row: Option<&[Pixel<T>]>,
        arena: &mut Vec<u8>,
        out_buf: &mut Vec<u8>
    ) -> () {
        let scan_line_size = size_of::<Pixel<T>>() * self.width;
        let bytes_per_ch = size_of::<Pixel<T>>() / 4;

        let mut none_tot: u64 = 0;
        let mut sub_tot: u64 = 0;
        let mut up_tot: u64 = 0;
        let mut avg_tot: u64 = 0;
        let mut paeth_tot: u64 = 0;
        
        for (col_idx, curr_pixel) in curr_row.iter().enumerate() {
            let x_bytes = curr_pixel.to_bytes();
            let a_bytes = if col_idx > 0 {
                curr_row[col_idx - 1].to_bytes()
            } else {
                [0; 8]
            };
            let b_bytes = match prev_row {
                Some(line) => line[col_idx].to_bytes(),
                None       => [0; 8]
            };
            let c_bytes = match prev_row {
                Some(line) if col_idx > 0 => line[col_idx - 1].to_bytes(),
                _                         => [0; 8]
            };
            
            for byte_idx in 0..bytes_per_ch {
                let x = x_bytes[byte_idx];
                let a = a_bytes[byte_idx];
                let b = b_bytes[byte_idx];
                let c = c_bytes[byte_idx];

                none_tot += x as u64;

                let sub = Filter::sub(x, a);
                sub_tot += sub as u64;
                arena[col_idx] = sub;
                
                let up = Filter::up(x, b);
                up_tot += up as u64;
                arena[scan_line_size + col_idx] = sub;
                
                let avg = Filter::avg(x, a, b);
                avg_tot += avg as u64;
                arena[scan_line_size * 2 + col_idx] = sub;
                
                let paeth = Filter::paeth(x, a, b, c);
                paeth_tot += paeth as u64;
                arena[scan_line_size * 3 + col_idx] = sub;
            }
        }

        let (filter, _) = [
            (Filter::None, none_tot),
            (Filter::Sub, sub_tot),
            (Filter::Up, up_tot),
            (Filter::Avg, avg_tot),
            (Filter::Paeth, paeth_tot),
        ].into_iter()
        .min_by_key(|(_, value)| *value)
        .unwrap();

        out_buf[row_idx * scan_line_size] = filter as u8;

        let start = row_idx * scan_line_size + 1;
        let end = row_idx * scan_line_size * 2 + 1;
        let bytes: Vec<u8>;

        out_buf[start..end].copy_from_slice(match filter {
            Filter::None => {
                //TODO: this allocates on the heap for every row, we can probably get away with
                //passing an array of bytes to this function and handling pixel boundaries manually
                bytes = Pixel::array_to_bytes(curr_row);
                &bytes[..]
            },
            Filter::Sub => {
                &arena[..scan_line_size]
            },
            Filter::Up => {
                &arena[scan_line_size..scan_line_size * 2]
            },
            Filter::Avg => {
                &arena[scan_line_size * 2..scan_line_size * 3]
            },
            Filter::Paeth => {
                &arena[scan_line_size * 3..scan_line_size * 4]
            }
        });
    }
}

pub struct Decoder {
    pub buf: Vec<u8>,
    pub metadata: Metadata,
    pub chunk_layout: Vec<ChunkType>,
}

impl Decoder {
    pub fn from_buf(buf: Vec<u8>) -> Result<Self, &'static str> {
        //TODO: check minimum png size
        if buf.len() < MIN_IMG_SIZE {
            return Err("Buffer is too small to contain a valid PNG image");
        }

        if buf[..HEADER.len()] != HEADER {
            return Err("PNG signature is missing or invalid");
        }

        let metadata = Metadata::from_buf(&buf[16..29].try_into().unwrap())?;

        return Ok(Decoder {
            buf: buf,
            metadata: metadata,
            chunk_layout: Vec::new(),
        });
    }

    pub fn decode(&mut self) -> Result<(), &'static str> {
        let mut idx = HEADER.len();

        while idx + MIN_CHUNK_SIZE <= self.buf.len() {
            let chunk_info: ChunkInfo = match self.buf[idx..idx + 8].try_into() {
                Ok(slice) => ChunkInfo::from_slice(slice),
                Err(_) => return Err("Failed to read chunk type"),
            };

            self.chunk_layout.push(chunk_info.chunk_type);

            println!(
                "Found chunk {:#?} of size {}; critical: {}, private: {}, safe to copy: {} at index {}",
                chunk_info.chunk_type,
                chunk_info.data_len,
                chunk_info.critical,
                chunk_info.private,
                chunk_info.safe_to_copy,
                idx
            );

            idx += 4;

            //TODO: parse chunk data
            //TODO: maybe using total chunk size is more clear here?
            let crc_start_idx = idx + chunk_info.data_len as usize + 4;

            match &self.buf[crc_start_idx..crc_start_idx + 4].try_into() {
                Ok(crc) => {
                    check_crc(
                        &self.buf[idx..crc_start_idx],
                        u32::from_be_bytes(*crc),
                    );
                    println!("Chunk checksum validated");
                }
                Err(_) => return Err("Invalid crc checksum"),
            }

            idx = crc_start_idx + 4;
        }

        self.validate_layout()?;

        return Ok(());
    }

    //TODO: validate ancillary chunks
    fn validate_layout(&self) -> Result<(), &'static str> {
        let chunk_count = self.chunk_layout.len();

        let mut has_ihdr = false;
        let mut has_plte = false;
        let mut has_idat = false;
        let mut has_iend = false;
        let mut idat_stream_ended = false;

        for (idx, chunk_type) in self.chunk_layout.iter().enumerate() {
            if idx == 0 && *chunk_type != ChunkType::IHDR {
                return Err("PNG datastreams must begin with an IHDR chunk");
            } else if idx == chunk_count - 1 && *chunk_type != ChunkType::IEND {
                return Err("PNG datastreams must end with an IEND chunk");
            }

            if has_idat && *chunk_type != ChunkType::IDAT {
                idat_stream_ended = true;
            }

            match chunk_type {
                ChunkType::IHDR => {
                    if idx != 0 {
                        return Err("Unexpected IHDR chunk");
                    }

                    if has_ihdr {
                        return Err("Duplicate IHDR chunk");
                    }

                    has_ihdr = true;
                }
                ChunkType::PLTE => {
                    if has_plte {
                        return Err("Duplicate PLTE chunk");
                    }

                    if has_idat {
                        return Err("PLTE chunk must precede IDAT chunks if present");
                    }

                    has_plte = true;
                }
                ChunkType::IDAT => {
                    if idat_stream_ended {
                        return Err("Non-contiguous IDAT block");
                    }

                    has_idat = true;
                }
                ChunkType::IEND => {
                    if idx != chunk_count - 1 {
                        return Err("Unexpected IEND chunk");
                    }

                    has_iend = true;
                }
                ChunkType::Unknown => {}
            }
        }

        if !has_ihdr {
            return Err("Missing critical IHDR chunk");
        } else if !has_iend {
            return Err("Missing critical IEND chunk");
        }

        return Ok(());
    }
}
