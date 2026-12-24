use crate::{PNG_HEADER, PngDataStream};

#[test]
fn convert() {
    let png_buf: Vec<u8> = std::fs::read("pippo.png").unwrap();

    assert_eq!(true, png_buf.starts_with(&PNG_HEADER));
    println!("Header: {:02X?}", &png_buf[..8]);

    let mut _bmp_buf: Vec<u8> = Vec::<u8>::with_capacity(75_000_000);
    let mut data_stream = PngDataStream::new(&png_buf);

    while let Some(mut _chunk) = data_stream.next() {
        //buf.append(&mut chunk);
    }
}

#[test]
#[should_panic]
fn uses_reserved_bit() {

}