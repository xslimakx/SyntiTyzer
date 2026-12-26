//! Decoding of compressed and non-WAV audio files (FLAC, MP3, OGG Vorbis, AIFF, M4A / AAC / ALAC, CAF, MKA)
//! into the same mono form the WAV reader gives.

use crate::wav::Wav;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::errors::Error;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

/// File extensions offered in the file windows, the browsers and drag and drop.
pub const EXTS: &[&str] = &["wav", "wave", "flac", "mp3", "ogg", "oga", "aif", "aiff", "aifc", "m4a", "mp4", "aac", "caf", "mka"];

/// Short list for messages.
pub const EXTS_TEXT: &str = "WAV, FLAC, MP3, OGG, AIFF, M4A, AAC, CAF";

/// Longest stretch that is decoded (mono samples): far more than any loader keeps, but it stops
/// an hour-long file from filling the memory.
const MAX_FRAMES: usize = 48_000 * 60 * 3;

pub fn is_audio(path: &std::path::Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| EXTS.iter().any(|x| x.eq_ignore_ascii_case(e)))
}

pub fn decode(path: &std::path::Path) -> Result<Wav, String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(e) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(e);
    }
    let fmt = FormatOptions { enable_gapless: true, ..Default::default() };
    let mut reader = symphonia::default::get_probe()
        .format(&hint, mss, &fmt, &MetadataOptions::default())
        .map_err(|_| format!("unknown audio format (supported: {EXTS_TEXT})"))?
        .format;
    let track = reader.tracks().iter().find(|t| t.codec_params.codec != CODEC_TYPE_NULL).ok_or("no audio track")?;
    let id = track.id;
    let mut rate = track.codec_params.sample_rate.unwrap_or(0);
    let mut decoder = symphonia::default::get_codecs().make(&track.codec_params, &DecoderOptions::default()).map_err(|_| "this audio codec is not supported (Opus, for example)".to_string())?;
    let mut mono = Vec::new();
    while mono.len() < MAX_FRAMES {
        // the end of the file (or a broken tail) ends the loop: keep what was decoded
        let Ok(packet) = reader.next_packet() else { break };
        if packet.track_id() != id {
            continue;
        }
        let buf = match decoder.decode(&packet) {
            Ok(b) => b,
            Err(Error::DecodeError(_)) => continue,
            Err(_) => break,
        };
        let spec = *buf.spec();
        let ch = spec.channels.count().max(1);
        rate = spec.rate;
        let mut s = SampleBuffer::<f32>::new(buf.capacity() as u64, spec);
        s.copy_interleaved_ref(buf);
        mono.extend(s.samples().chunks_exact(ch).map(|f| {
            let v = f.iter().sum::<f32>() / ch as f32;
            if v.is_finite() { v } else { 0.0 }
        }));
    }
    if mono.is_empty() || rate == 0 {
        return Err("no audio in the file".into());
    }
    Ok(Wav { rate, mono, clm: None })
}
