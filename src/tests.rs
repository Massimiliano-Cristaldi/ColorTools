use crate::ColorComposition;
use crate::Pixel;
use crate::bmp;
use crate::png;

#[test]
fn parse_int() {
    let pixel = Pixel::from_int(0x7F005EFF, ColorComposition::RGBA8).unwrap();
    assert_eq!(0x7F, pixel.r);
    assert_eq!(0x00, pixel.g);
    assert_eq!(0x5E, pixel.b);
    assert_eq!(0xFF, pixel.a);

    let pixel = Pixel::from_int(0xFF5E007F, ColorComposition::ABGR8).unwrap();
    assert_eq!(0x7F, pixel.r);
    assert_eq!(0x00, pixel.g);
    assert_eq!(0x5E, pixel.b);
    assert_eq!(0xFF, pixel.a);

    let pixel = Pixel::from_int(0x7F005E, ColorComposition::RGB8).unwrap();
    assert_eq!(0x7F, pixel.r);
    assert_eq!(0x00, pixel.g);
    assert_eq!(0x5E, pixel.b);
    assert_eq!(0xFF, pixel.a);

    let pixel = Pixel::from_int(0x5E007F, ColorComposition::BGR8).unwrap();
    assert_eq!(0x7F, pixel.r);
    assert_eq!(0x00, pixel.g);
    assert_eq!(0x5E, pixel.b);
    assert_eq!(0xFF, pixel.a);

    // let pixel = Pixel::from_int(0x5E007F, ColorComposition::BGR8).unwrap();
    // assert_eq!(0x7F, pixel.r);
    // assert_eq!(0x00, pixel.g);
    // assert_eq!(0x5E, pixel.b);
    // assert_eq!(0xFF, pixel.a);
}

#[test]
#[allow(unused_variables)]
fn encode() {
    let bmp_buf: Vec<u8> = std::fs::read("pippo.bmp").unwrap();
    let bmp_decoder = bmp::Decoder::from_buf(bmp_buf).unwrap();

    let pixel_array = bmp_decoder.get_pixel_array().unwrap();

    assert_eq!(
        bmp_decoder.metadata.width * bmp_decoder.metadata.height,
        pixel_array.len()
    );

    assert_eq!(
        Pixel::from_int(0x0E0F11FF, ColorComposition::RGBA8),
        Ok(pixel_array[0])
    );

    assert_eq!(
        Pixel::from_int(0x1F2025FF, ColorComposition::RGBA8),
        Ok(pixel_array.last().unwrap().to_owned())
    );

    let png_encoder = png::Encoder::from_pixel_array(pixel_array);
}

#[test]
fn decode() {
    let png_buf: Vec<u8> = std::fs::read("pippo.png").unwrap();
    let png_decoder = png::Decoder::from_buf(png_buf).unwrap_or_else(|err| panic!("{}", err));

    let _px_buf: Vec<u8> = Vec::<u8>::with_capacity(
        png_decoder.metadata.width * png_decoder.metadata.height * size_of::<Pixel>()
    );
}

#[test]
#[should_panic]
fn uses_reserved_bit() {
    panic!()
}
