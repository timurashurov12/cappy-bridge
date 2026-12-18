//! Картинки для сверки: PNG → RGBA и обратно, уменьшение без сглаживания.

pub struct Image {
    pub width: usize,
    pub height: usize,
    /// RGBA, по 4 байта на пиксель, строка за строкой.
    pub pixels: Vec<u8>,
}

pub fn decode(bytes: &[u8]) -> Result<Image, String> {
    let mut decoder = png::Decoder::new(bytes);
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|e| format!("PNG: {e}"))?;
    let mut buffer = vec![0; reader.output_buffer_size()];
    let frame = reader.next_frame(&mut buffer).map_err(|e| format!("PNG: {e}"))?;
    let source = &buffer[..frame.buffer_size()];
    let pixels = match frame.color_type {
        png::ColorType::Rgba => source.to_vec(),
        png::ColorType::Rgb => source.chunks(3).flat_map(|rgb| [rgb[0], rgb[1], rgb[2], 255]).collect(),
        png::ColorType::Grayscale => source.iter().flat_map(|&gray| [gray, gray, gray, 255]).collect(),
        png::ColorType::GrayscaleAlpha => source
            .chunks(2)
            .flat_map(|gray_alpha| [gray_alpha[0], gray_alpha[0], gray_alpha[0], gray_alpha[1]])
            .collect(),
        png::ColorType::Indexed => return Err("PNG: палитра не развернулась".into()),
    };
    Ok(Image { width: frame.width as usize, height: frame.height as usize, pixels })
}

pub fn encode(image: &Image) -> Vec<u8> {
    let mut output = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut output, image.width as u32, image.height as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().expect("PNG: заголовок");
        writer.write_image_data(&image.pixels).expect("PNG: данные");
    }
    output
}

pub fn resize(image: &Image, width: usize, height: usize) -> Image {
    let mut pixels = vec![0u8; width * height * 4];
    for y in 0..height {
        let source_y = (y * image.height / height).min(image.height - 1);
        for x in 0..width {
            let source_x = (x * image.width / width).min(image.width - 1);
            let source_index = (source_y * image.width + source_x) * 4;
            let target_index = (y * width + x) * 4;
            pixels[target_index..target_index + 4].copy_from_slice(&image.pixels[source_index..source_index + 4]);
        }
    }
    Image { width, height, pixels }
}
