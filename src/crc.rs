const CRC_TABLE: [u32; 256] = generate_crc_table();
const CRC_MAGIC: u32 = 0xedb88320;

const fn generate_crc_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut i = 0;

    while i < 256 {
        table[i] = calc_crc_entry(i as u32);
        i += 1;
    }

    table
}

const fn calc_crc_entry(mut table_idx: u32) -> u32 {
    let mut byte_idx = 0;

    while byte_idx < 8 {
        if table_idx & 1 != 0 {
            table_idx = CRC_MAGIC ^ (table_idx >> 1);
        } else {
            table_idx >>= 1;
        }

        byte_idx += 1;
    }

    table_idx
}

pub fn check_crc(buf: &[u8], expected: u32) -> () {
    let mut checksum: u32 = 0xffffffff;
    
    for byte in buf {
        let table_idx = ((checksum as u8 ^ byte) & 0xff) as usize;
        checksum = CRC_TABLE[table_idx] ^ (checksum >> 8);
    }

    assert_eq!(expected, checksum ^ 0xffffffff);
}