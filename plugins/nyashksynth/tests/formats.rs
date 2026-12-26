//! Every supported audio format loads; the files in tests/data are a 440 Hz sine, 0.25 s.
use nyashksynth::sample::NSample;

fn crossings_per_second(x: &[f32]) -> f32 {
    let mid = &x[x.len() / 5..x.len() * 4 / 5];
    let n = mid.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
    n as f32 * 44100.0 / mid.len() as f32
}

#[test]
fn compressed_and_other_formats_load() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data");
    for f in ["tone.flac", "tone.mp3", "tone.ogg", "tone.m4a", "tone_alac.m4a", "tone.aiff"] {
        let s = NSample::from_file(&dir.join(f)).unwrap_or_else(|e| panic!("{f}: {e}"));
        assert!(s.data.len() > 9_000 && s.data.len() < 15_000, "{f}: {} samples", s.data.len());
        let hz = crossings_per_second(&s.data);
        assert!((hz - 440.0).abs() < 8.0, "{f}: {hz} Hz");
    }
}

#[test]
fn a_file_that_is_not_audio_is_refused() {
    let p = std::env::temp_dir().join(format!("syntityzer_bad_{}.mp3", std::process::id()));
    std::fs::write(&p, b"this is just some text, not audio at all").unwrap();
    assert!(NSample::from_file(&p).is_err());
    let _ = std::fs::remove_file(p);
}
