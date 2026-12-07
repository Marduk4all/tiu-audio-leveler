//! Brummfilter in der ganzen Kette.

use tiu_audio_leveler_io::{AudioSink, AudioSource, AudioSpec, SampleFormat, WavReader, WavWriter};
use tiu_audio_leveler_pipeline::{CancelToken, JobOptions, NoProgress, Settings, process_file};

const RATE: u32 = 48_000;

/// Amplitude eines Tons (Korrelation über ganze Sekunden).
fn amplitude(x: &[f32], hz: f64) -> f64 {
    let (mut s, mut c) = (0.0, 0.0);
    for (i, v) in x.iter().enumerate() {
        let p = std::f64::consts::TAU * hz * i as f64 / RATE as f64;
        s += *v as f64 * p.sin();
        c += *v as f64 * p.cos();
    }
    2.0 * (s * s + c * c).sqrt() / x.len() as f64
}

#[test]
fn detected_hum_is_removed_and_reported() {
    let dir = std::env::temp_dir().join(format!("tiu-hum-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (input, output) = (dir.join("in.wav"), dir.join("out.wav"));
    let n = RATE as usize * 10;
    let mut seed = 1u32;
    let x: Vec<f32> = (0..n)
        .map(|i| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let noise = (seed >> 8) as f32 / (1u32 << 23) as f32 - 1.0;
            let t = std::f64::consts::TAU * i as f64 / RATE as f64;
            0.01 * noise
                + (0.05 * (50.0 * t).sin() + 0.02 * (150.0 * t).sin() + 0.1 * (997.0 * t).sin())
                    as f32
        })
        .collect();
    let spec = AudioSpec {
        sample_rate: RATE,
        channels: 1,
        format: SampleFormat::Float32,
    };
    let mut w = Box::new(WavWriter::create(&input, spec).unwrap());
    w.write(std::slice::from_ref(&x), n).unwrap();
    w.finalize().unwrap();

    // Nur Brummfilter, damit die Messung eindeutig ist.
    let mut s = Settings::default();
    for key in [
        "highpass",
        "denoise",
        "knock",
        "leveler",
        "gate",
        "compressor",
        "loudness",
        "limiter",
    ] {
        s.set_value(&format!("{key}.enabled"), false.into())
            .unwrap();
    }
    let report = process_file(
        &input,
        &output,
        &s,
        &JobOptions::default(),
        0,
        &NoProgress,
        &CancelToken::new(),
    )
    .unwrap();
    let hum = report.hum.expect("Brummen im Bericht");
    assert_eq!(hum.base_hz, 50);

    let mut r = WavReader::open(&output).unwrap();
    let mut buf = vec![Vec::new()];
    r.seek(RATE as u64 * 2).unwrap();
    r.read(&mut buf, RATE as usize * 5).unwrap();
    let y = &buf[0];
    assert!(amplitude(y, 50.0) < 0.002, "{}", amplitude(y, 50.0));
    assert!(amplitude(y, 150.0) < 0.001, "{}", amplitude(y, 150.0));
    assert!((amplitude(y, 997.0) - 0.1).abs() < 0.002);
    std::fs::remove_dir_all(dir).unwrap();
}
