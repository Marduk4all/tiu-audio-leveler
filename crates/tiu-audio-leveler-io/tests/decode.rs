//! Andere Eingabeformate: Länge, Lage und (verlustfrei) bitgenauer Inhalt.
//! Testdateien: 0,5 s leises Rauschen mit einem Stoß ab Sample 8000,
//! mit ffmpeg (`tone-itunes.m4a`: `afconvert`) aus `data/ref.wav` erzeugt.

use std::path::PathBuf;
use tiu_audio_leveler_io::{SampleFormat, open_source};

fn data(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data")
        .join(name)
}

fn load(name: &str) -> (Vec<Vec<f32>>, SampleFormat, Option<String>) {
    let mut src = open_source(&data(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
    let spec = src.spec();
    assert_eq!(spec.sample_rate, 44_100, "{name}");
    let mut all = vec![Vec::new(); spec.channels as usize];
    let mut buf = all.clone();
    while src.read(&mut buf, 4096).unwrap() > 0 {
        for (a, b) in all.iter_mut().zip(&buf) {
            a.extend_from_slice(b);
        }
    }
    assert_eq!(all[0].len() as u64, src.total_frames(), "{name}");
    (all, spec.format, src.codec().map(String::from))
}

/// Erstes Sample des Rauschstoßes.
fn onset(x: &[f32]) -> usize {
    x.iter().position(|v| v.abs() > 0.05).expect("Stoß")
}

#[test]
fn lossless_formats_are_bit_exact() {
    let (reference, _, none) = load("ref.wav");
    assert_eq!(none, None);
    for name in ["tone.flac", "tone-alac.m4a", "tone.aiff"] {
        let (x, format, codec) = load(name);
        assert_eq!(format, SampleFormat::Int16, "{name}");
        assert!(codec.is_some(), "{name}");
        assert_eq!(x, reference, "{name}");
    }
}

#[test]
fn lossy_formats_keep_length_and_position() {
    let (reference, _, _) = load("ref.wav");
    for name in ["tone.mp3", "tone.m4a"] {
        let (x, format, _) = load(name);
        assert_eq!(format, SampleFormat::Int24, "{name}");
        assert_eq!(x[0].len(), reference[0].len(), "{name}");
        let shift = onset(&x[0]) as i64 - onset(&reference[0]) as i64;
        assert!(shift.abs() <= 8, "{name}: Versatz {shift}");
    }
    let (x, _, _) = load("tone.ogg");
    assert_eq!(x.len(), 2);
    let shift = onset(&x[0]) as i64 - onset(&reference[0]) as i64;
    assert!(shift.abs() <= 8, "ogg: Versatz {shift}");
}

#[test]
fn apple_gapless_info_removes_the_encoder_delay() {
    let (reference, _, _) = load("ref.wav");
    let (x, _, _) = load("tone-itunes.m4a");
    assert_eq!(x[0].len(), reference[0].len());
    let shift = onset(&x[0]) as i64 - onset(&reference[0]) as i64;
    assert!(shift.abs() <= 8, "Versatz {shift}");
}

/// Setzt die Tonspur im Video später ein, bleibt das als Stille erhalten.
#[test]
fn delayed_audio_track_keeps_its_start_time() {
    let (reference, _, _) = load("ref.wav");
    let (x, _, _) = load("tone-delayed.m4a");
    // 0,25 s bei 44,1 kHz; die Schnittliste rundet auf ihre Zeitbasis.
    let delay = 11_025;
    let shift = onset(&x[0]) as i64 - onset(&reference[0]) as i64;
    assert!((shift - delay).abs() <= 50, "Versatz {shift}");
    assert!((x[0].len() as i64 - reference[0].len() as i64 - delay).abs() <= 50);
    assert!(x[0][..delay as usize - 2000].iter().all(|&v| v == 0.0));
}

#[test]
fn unknown_encoder_delay_is_reported() {
    for name in ["tone.aac", "tone-noinfo.mp3"] {
        let src = open_source(&data(name)).unwrap();
        assert!(
            src.warnings().iter().any(|w| w.contains("Encoder-Vorlauf")),
            "{name}: {:?}",
            src.warnings()
        );
    }
    for name in ["tone.m4a", "tone.mp3", "tone-itunes.m4a", "tone.flac"] {
        let src = open_source(&data(name)).unwrap();
        assert!(src.warnings().is_empty(), "{name}: {:?}", src.warnings());
    }
}

/// Opus aus `ffmpeg` (libopus): immer 48 kHz, Pre-Skip entfernt, exakte Länge.
#[test]
fn opus_input_is_decoded_in_place() {
    let mut src = open_source(&data("tone.opus")).unwrap();
    assert_eq!(src.spec().sample_rate, 48_000);
    assert_eq!(src.codec(), Some("OPUS"));
    let mut x = vec![Vec::new(); src.spec().channels as usize];
    let mut buf = x.clone();
    while src.read(&mut buf, 4096).unwrap() > 0 {
        for (a, b) in x.iter_mut().zip(&buf) {
            a.extend_from_slice(b);
        }
    }
    // 0,5 s bei 44,1 kHz ergeben 24 000 Frames bei 48 kHz; der Stoß beginnt bei 8000/44100 s.
    assert!((x[0].len() as i64 - 24_000).abs() <= 1, "{}", x[0].len());
    let (reference, _, _) = load("ref.wav");
    let expected = onset(&reference[0]) as f64 * 48_000.0 / 44_100.0;
    let shift = onset(&x[0]) as f64 - expected;
    assert!(shift.abs() <= 12.0, "Versatz {shift}");
    assert!(src.warnings().is_empty());
}

#[test]
fn garbage_is_rejected() {
    let path = std::env::temp_dir().join(format!("tiu-garbage-{}.mp3", std::process::id()));
    std::fs::write(&path, b"das ist keine Audiodatei".repeat(100)).unwrap();
    assert!(open_source(&path).is_err());
    std::fs::remove_file(path).unwrap();
}

/// Ein Cover von mehreren MB vor dem Ton (ID3v2) darf das Öffnen nicht
/// verhindern (symphonia sucht standardmäßig nur 1 MB tief).
#[test]
fn large_embedded_cover_does_not_block_opening() {
    let audio = std::fs::read(data("tone-noinfo.mp3")).unwrap();
    // ID3v2.4-Kopf mit 3 MB Füllung (synchsafe Größe), danach der MP3-Ton.
    let pad: usize = 3 * 1024 * 1024;
    let size = [
        ((pad >> 21) & 0x7f) as u8,
        ((pad >> 14) & 0x7f) as u8,
        ((pad >> 7) & 0x7f) as u8,
        (pad & 0x7f) as u8,
    ];
    let mut file = vec![b'I', b'D', b'3', 4, 0, 0];
    file.extend_from_slice(&size);
    file.resize(10 + pad, 0);
    // Das eigene Tag der Testdatei überspringen (synchsafe Größe + 10 Byte).
    let plain: &[u8] = if audio.starts_with(b"ID3") {
        let n = audio[6..10]
            .iter()
            .fold(0usize, |a, &b| (a << 7) | b as usize);
        &audio[10 + n..]
    } else {
        &audio
    };
    file.extend_from_slice(plain);
    let path = std::env::temp_dir().join("tiu-big-cover-test.mp3");
    std::fs::write(&path, &file).unwrap();
    let src = open_source(&path);
    std::fs::remove_file(&path).ok();
    let src = src.expect("MP3 mit großem Metadatenblock muss sich öffnen lassen");
    assert!(src.total_frames() > 0);
}
