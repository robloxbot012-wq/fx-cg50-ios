use std::fs::File;
use std::io::{BufWriter, Write};
use miniz_oxide::deflate::compress_to_vec_zlib;
use crc32fast::Hasher;

pub fn write_rgba_png(path: &str, width: usize, height: usize, rgba: &[u8]) -> std::io::Result<()> {
    let file = File::create(path)?;
    let mut writer = BufWriter::new(file);

    // PNG Signature
    writer.write_all(&[137, 80, 78, 71, 13, 10, 26, 10])?;

    // IHDR Chunk
    let mut ihdr_data = Vec::new();
    ihdr_data.extend_from_slice(&(width as u32).to_be_bytes());
    ihdr_data.extend_from_slice(&(height as u32).to_be_bytes());
    ihdr_data.push(8); // Bit depth
    ihdr_data.push(6); // Color type (RGBA)
    ihdr_data.push(0); // Compression method
    ihdr_data.push(0); // Filter method
    ihdr_data.push(0); // Interlace method
    write_chunk(&mut writer, "IHDR", &ihdr_data)?;

    // IDAT Chunk
    let mut raw_data = Vec::with_capacity((width * 4 + 1) * height);
    for y in 0..height {
        raw_data.push(0); // Filter byte (None)
        let start = y * width * 4;
        let end = start + width * 4;
        raw_data.extend_from_slice(&rgba[start..end]);
    }

    let compressed = compress_to_vec_zlib(&raw_data, 6);
    write_chunk(&mut writer, "IDAT", &compressed)?;

    // IEND Chunk
    write_chunk(&mut writer, "IEND", &[])?;

    Ok(())
}

fn write_chunk<W: Write>(writer: &mut W, chunk_type: &str, data: &[u8]) -> std::io::Result<()> {
    let len = data.len() as u32;
    writer.write_all(&len.to_be_bytes())?;

    let mut hasher = Hasher::new();
    hasher.update(chunk_type.as_bytes());
    hasher.update(data);
    let crc = hasher.finalize();

    writer.write_all(chunk_type.as_bytes())?;
    writer.write_all(data)?;
    writer.write_all(&crc.to_be_bytes())?;

    Ok(())
}