use crate::Pixel;
use crate::crc::check_crc;
use core::{fmt, panic};

const HEADER: [u8; 8] = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
const MIN_IMG_SIZE: usize = 67;
const MIN_CHUNK_SIZE: usize = 12;
const IHDR_SIZE: usize = 13;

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
pub struct Encoder {
    idx: usize,
    pixel_array: Vec<Pixel>,
}

impl Encoder {
    //TODO: change to Result<Self, Err> and validate buffer size
    pub fn from_pixel_array(pixel_array: Vec<Pixel>) -> Result<Self, &'static str> {
        if pixel_array.len() == 0 {
            return Err("Input array must not be empty");
        }

        //TODO: alpha compression
        
        
        return Ok(Encoder {
            idx: 0,
            pixel_array: pixel_array,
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
