//! MP3 bounce using the pure-Rust `rusty_mp3` encoder.

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

use rusty_mp3::{Mp3Encoder, Mp3EncoderConfig};

/// Studio bounce bitrate. CBR keeps file size predictable for sharing.
const MP3_BITRATE_KBPS: u32 = 192;

/// Write mono f32 samples as a 192 kbps MP3.
pub fn write_mp3(path: &Path, sample_rate: u32, samples: &[f32]) -> std::io::Result<()> {
    if samples.is_empty() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "nothing to encode",
        ));
    }
    let pcm: Vec<f32> = samples.iter().map(|s| s.clamp(-1.0, 1.0)).collect();
    let mut encoder = Mp3Encoder::new(Mp3EncoderConfig {
        bitrate_kbps: MP3_BITRATE_KBPS,
        vbr_quality: None,
    });
    encoder
        .push_pcm_f32(&pcm, 1, sample_rate)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e.to_string()))?;
    encoder.finish();

    let mut bytes = Vec::new();
    loop {
        match encoder.next_packet() {
            Ok(packet) => bytes.extend_from_slice(&packet),
            Err(rusty_mp3::Error::Again) => continue,
            Err(rusty_mp3::Error::Eof) => break,
            Err(e) => {
                return Err(std::io::Error::new(std::io::ErrorKind::Other, e.to_string()));
            }
        }
    }
    if bytes.is_empty() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::Other,
            "MP3 encoder produced no data",
        ));
    }
    let mut file = BufWriter::new(File::create(path)?);
    file.write_all(&bytes)?;
    file.flush()?;
    Ok(())
}
