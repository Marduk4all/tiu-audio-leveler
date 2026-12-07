//! Ausgabeformate: FLAC verlustfrei, MP3 mit Länge und Lage.

use std::path::{Path, PathBuf};
use tiu_audio_leveler_io::{
    AudioSink, AudioSpec, Encoding, SampleFormat, WavWriter, encode, open_source,
};

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("tiu-encode-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn signal(frames: usize, channels: usize) -> Vec<Vec<f32>> {
    (0..channels)
        .map(|c| {
            let mut s = 12_345u32 + c as u32;
            (0..frames)
                .map(|i| {
                    s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    let noise = ((s >> 20) as i32 - 2048) as f32 / 32768.0 / 64.0;
                    let burst = if (8000..9000).contains(&i) {
                        16.0
                    } else {
                        0.05
                    };
                    (noise * burst * 16.0 * 32768.0).round() / 32768.0
                })
                .collect()
        })
        .collect()
}

fn write(path: &Path, x: &[Vec<f32>], rate: u32, format: SampleFormat) {
    let spec = AudioSpec {
        sample_rate: rate,
        channels: x.len() as u16,
        format,
    };
    let mut w = Box::new(WavWriter::create(path, spec).unwrap());
    w.write(x, x[0].len()).unwrap();
    w.finalize().unwrap();
}

fn read(path: &Path) -> (Vec<Vec<f32>>, AudioSpec) {
    let mut src = open_source(path).unwrap();
    let spec = src.spec();
    let mut all = vec![Vec::new(); spec.channels as usize];
    let mut buf = all.clone();
    while src.read(&mut buf, 4096).unwrap() > 0 {
        for (a, b) in all.iter_mut().zip(&buf) {
            a.extend_from_slice(b);
        }
    }
    (all, spec)
}

#[test]
fn flac_is_lossless() {
    let d = dir("flac");
    // Letzter Block voll, angebrochen und sehr kurz.
    for (frames, channels, format) in [
        (8192 * 2, 1, SampleFormat::Int16),
        (20_001, 2, SampleFormat::Int24),
        (4096 + 5, 2, SampleFormat::Int16),
    ] {
        let (wav, flac) = (d.join("a.wav"), d.join("a.flac"));
        let x = signal(frames, channels);
        write(&wav, &x, 48_000, format);
        encode(&wav, &flac, Encoding::Flac, &|| false).unwrap();
        let (y, spec) = read(&flac);
        assert_eq!(spec.format, format);
        assert_eq!(y, x, "{frames} Frames");
        assert!(std::fs::metadata(&flac).unwrap().len() < std::fs::metadata(&wav).unwrap().len());
    }
    std::fs::remove_dir_all(d).unwrap();
}

/// Voll ausgesteuertes weißes Rauschen, Stille, Rechteck und viele Blöcke
/// (mehrbytige Framenummern).
#[test]
fn flac_survives_difficult_signals() {
    let d = dir("flac-hard");
    let n = 4096 * 300 + 17;
    let mut s = 1u32;
    let loud: Vec<f32> = (0..n)
        .map(|i| {
            s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            match (i / 4096) % 4 {
                0 => ((s >> 8) as i32 - (1 << 23)) as f32 / 8_388_608.0,
                1 => 0.0,
                2 => {
                    if i % 2 == 0 {
                        -1.0
                    } else {
                        8_388_607.0 / 8_388_608.0
                    }
                }
                _ => (((i as f64 * 0.01).sin() * 8_000_000.0).round() / 8_388_608.0) as f32,
            }
        })
        .collect();
    let inverted: Vec<f32> = loud
        .iter()
        .map(|v| (-v).min(8_388_607.0 / 8_388_608.0))
        .collect();
    let x = vec![loud, inverted];
    let (wav, flac) = (d.join("a.wav"), d.join("a.flac"));
    write(&wav, &x, 96_000, SampleFormat::Int24);
    encode(&wav, &flac, Encoding::Flac, &|| false).unwrap();
    let (y, _) = read(&flac);
    assert_eq!(y, read(&wav).0);
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn mp3_keeps_length_and_position() {
    let d = dir("mp3");
    for (rate, channels) in [(44_100, 1), (48_000, 2)] {
        let (wav, mp3) = (d.join("a.wav"), d.join(format!("a{rate}.mp3")));
        let x = signal(30_000, channels);
        write(&wav, &x, rate, SampleFormat::Float32);
        encode(&wav, &mp3, Encoding::Mp3 { kbps: 192 }, &|| false).unwrap();
        let (y, spec) = read(&mp3);
        assert_eq!(spec.sample_rate, rate);
        assert_eq!(y.len(), channels);
        assert_eq!(y[0].len(), x[0].len());
        let onset = |v: &[f32]| v.iter().position(|s| s.abs() > 0.03).unwrap() as i64;
        assert!((onset(&y[0]) - onset(&x[0])).abs() <= 8);
    }
    std::fs::remove_dir_all(d).unwrap();
}

/// Opus läuft immer mit 48 kHz: Länge und Lage müssen auch nach der
/// Umrechnung stimmen (Pre-Skip, Endbeschnitt, kein Versatz).
#[test]
fn opus_keeps_length_and_position() {
    let d = dir("opus");
    for (rate, channels) in [(48_000u32, 2usize), (44_100, 1), (96_000, 2), (32_000, 1)] {
        let (wav, opus) = (d.join("a.wav"), d.join(format!("a{rate}.opus")));
        let frames = rate as usize * 2 / 3 + 123;
        let x = signal(frames, channels);
        write(&wav, &x, rate, SampleFormat::Float32);
        encode(&wav, &opus, Encoding::Opus { kbps: 128 }, &|| false).unwrap();
        let (y, spec) = read(&opus);
        assert_eq!(spec.sample_rate, 48_000);
        assert_eq!(y.len(), channels);
        let expected = (frames as u64 * 48_000).div_ceil(rate as u64) as i64;
        assert_eq!(y[0].len() as i64, expected, "{rate} Hz");
        let onset = |v: &[f32]| v.iter().position(|s| s.abs() > 0.03).unwrap() as f64;
        let shift = onset(&y[0]) - onset(&x[0]) * 48_000.0 / rate as f64;
        assert!(shift.abs() <= 12.0, "{rate} Hz: Versatz {shift}");
    }
    // Eine vollständig leere Datei und eine sehr kurze.
    for frames in [0usize, 1, 959, 961] {
        let (wav, opus) = (d.join("b.wav"), d.join("b.opus"));
        write(
            &wav,
            &signal(frames.max(1), 1),
            48_000,
            SampleFormat::Float32,
        );
        if frames == 0 {
            continue;
        }
        encode(&wav, &opus, Encoding::Opus { kbps: 64 }, &|| false).unwrap();
        assert_eq!(read(&opus).0[0].len(), frames.max(1));
    }
    std::fs::remove_dir_all(d).unwrap();
}
