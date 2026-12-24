#[cfg(test)]
mod tests;
mod crc;

use core::panic;
use std::println;
use crc::check_crc;

pub const PNG_HEADER: [u8; 8] = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];

#[derive(Debug, PartialEq)]
enum PngChunkType {
    IHDR,
    PLTE,
    IDAT,
    IEND,
    Unknown,
}

struct PngChunkInfo {
    chunk_type: PngChunkType,
    data_len: u32,
    critical: bool,
    private: bool,
    safe_to_copy: bool,
}

impl PngChunkInfo {
    fn from_slice(slice: [u8; 8]) -> Self {
        let data_len = match slice[..4].try_into() {
            Ok(slice) => u32::from_be_bytes(slice),
            Err(_) => panic!("Invalid chunk length"),
        };

        let chunk_type = match &slice[4..8] {
            bytes if bytes.eq_ignore_ascii_case(b"IHDR") => PngChunkType::IHDR,
            bytes if bytes.eq_ignore_ascii_case(b"PLTE") => PngChunkType::PLTE,
            bytes if bytes.eq_ignore_ascii_case(b"IDAT") => PngChunkType::IDAT,
            bytes if bytes.eq_ignore_ascii_case(b"IEND") => PngChunkType::IEND,
            bytes if bytes.is_ascii()                    => PngChunkType::Unknown,
            _                                            => panic!("Chunk name is not valid ascii")
        };

        let mask = 1 << 5;
        let critical = slice[4] & mask == 0;

        if critical && chunk_type == PngChunkType::Unknown {
            panic!("Unknown critical chunk");
        }

        if slice[6] & mask != 0 {
            panic!("Use of reserved bit");
        }

        let private = slice[5] & mask != 0;
        let safe_to_copy = slice[7] & mask != 0;

        return PngChunkInfo {
            chunk_type: chunk_type,
            data_len,
            critical: critical,
            private: private,
            safe_to_copy: safe_to_copy,
        };
    }
}

pub struct PngDataStream<'a> {
    idx: usize,
    data: &'a Vec<u8>,
}

impl<'a> PngDataStream<'a> {
    fn new(data: &'a Vec<u8>) -> Self {
        return PngDataStream {
            idx: PNG_HEADER.len(),
            data: data,
        };
    }
}

impl<'a> Iterator for PngDataStream<'a> {
    //type Item = &'a Vec<u8>;
    type Item = ();

    fn next(&mut self) -> Option<Self::Item> {
        //TODO: check for idx overflow
        if self.idx >= self.data.len() {
            return None;
        }

        let chunk_info: PngChunkInfo = match self.data[self.idx..self.idx + 8].try_into() {
            Ok(slice) => PngChunkInfo::from_slice(slice),
            Err(_)    => panic!("Failed to read chunk type"),
        };

        println!(
            "Found chunk {:#?} of size {}; critical: {}, private: {}, safe to copy: {}",
            chunk_info.chunk_type, chunk_info.data_len, chunk_info.critical, chunk_info.private, chunk_info.safe_to_copy
        );

        self.idx += 4;

        //We're at start of chunk type

        //TODO: parse chunk data
        //TODO: maybe using total chunk size is more clear here?
        let crc_start_idx = self.idx + chunk_info.data_len as usize + 4;

        match &self.data[crc_start_idx..crc_start_idx + 4].try_into() {
            Ok(crc) => {
                check_crc(
                    &self.data[self.idx..crc_start_idx],
                    u32::from_be_bytes(*crc),
                );
                println!("Chunk checksum validated");
            },
            Err(_) => panic!("Invalid crc checksum")
        }

        self.idx = crc_start_idx + 4;

        return Some(());
    }
}