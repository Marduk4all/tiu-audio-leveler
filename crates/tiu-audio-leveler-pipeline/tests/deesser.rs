//! Akzeptanztest De-Esser: Zischlaute werden gedämpft, Vokale bleiben,
//! Länge und Zeitlage ändern sich nicht.

use std::path::Path;
use tiu_audio_leveler_io::SampleFormat;
use tiu_audio_leveler_pipeline::{
    BitDepth, CancelToken, DitherMode, FileReport, JobOptions, NoProgress, Settings, process_file,
};
use tiu_audio_leveler_testkit::{read_wav, temp_dir, write_wav};

const RATE: u32 = 48_000;

fn run(input: &Path, output: &Path, s: &Settings) -> FileReport {
    process_file(
        input,
        output,
        s,
        &JobOptions::default(),
        0,
        &NoProgress,
        &CancelToken::new(),
    )
    .unwrap()
}

fn isolated() -> Settings {
    let mut s = Settings::default();
    for key in [
        "hum",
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
    s.output.bit_depth = BitDepth::F32;
    s.output.dither = DitherMode::Off;
    s
}

fn tones(secs: f64, freqs: &[f64], total_db: f64) -> Vec<f32> {
    let a = 10f64.powf(total_db / 20.0) * 2f64.sqrt() / (freqs.len() as f64).sqrt();
    (0..(RATE as f64 * secs) as usize)
        .map(|i| {
            freqs
                .iter()
                .map(|f| a * (2.0 * std::f64::consts::PI * f * i as f64 / RATE as f64).sin())
                .sum::<f64>() as f32
        })
        .collect()
}

fn rms_db(x: &[f32], a: usize, b: usize) -> f64 {
    10.0 * (x[a..b].iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / (b - a) as f64).log10()
}

/// Vokal (1 s), Zischlaut (1 s), Vokal (1 s).
fn scene() -> Vec<f32> {
    let vowel: Vec<f64> = (1..=16).map(|k| 150.0 * k as f64).collect();
    let sibilant: Vec<f64> = (0..11).map(|k| 5500.0 + 250.0 * k as f64).collect();
    let mut x = tones(1.0, &vowel, -22.0);
    x.extend(tones(1.0, &sibilant, -22.0));
    x.extend(tones(1.0, &vowel, -22.0));
    x
}

#[test]
fn sibilants_are_reduced_vowels_stay() {
    let dir = temp_dir("deesser");
    let x = scene();
    let input = dir.join("in.wav");
    write_wav(&input, RATE, SampleFormat::Float32, &vec![x.clone()]);

    let mut s = isolated();
    s.deesser.enabled = true;
    let out = dir.join("out.wav");
    let r = run(&input, &out, &s);
    let y = read_wav(&out).1.remove(0);
    assert_eq!(y.len(), x.len(), "Länge unverändert");

    let r_ = RATE as usize;
    let sib = rms_db(&x, r_ + r_ / 4, 2 * r_ - r_ / 4) - rms_db(&y, r_ + r_ / 4, 2 * r_ - r_ / 4);
    let vow = rms_db(&x, r_ / 4, r_ - r_ / 4) - rms_db(&y, r_ / 4, r_ - r_ / 4);
    eprintln!(
        "Zischlaut −{sib:.2} dB, Vokal −{vow:.3} dB, {:?}",
        r.deesser
    );
    assert!(sib > 3.0, "Zischlaut nur {sib:.2} dB gedämpft");
    assert!(vow.abs() < 0.1, "Vokal um {vow:.3} dB verändert");
    let rep = r.deesser.expect("De-Esser im Bericht");
    assert!(rep.max_reduction_db > 3.0 && rep.max_reduction_db <= 6.01);
    assert!(
        (0.2..0.5).contains(&rep.active_fraction),
        "{}",
        rep.active_fraction
    );
}

#[test]
fn off_or_zero_reduction_is_bit_identical_and_not_reported() {
    let dir = temp_dir("deesser-off");
    let x = scene();
    let input = dir.join("in.wav");
    write_wav(&input, RATE, SampleFormat::Float32, &vec![x]);

    let off = isolated();
    let mut zero = isolated();
    zero.deesser.enabled = true;
    zero.deesser.max_reduction_db = 0.0;
    let a = run(&input, &dir.join("a.wav"), &off);
    let b = run(&input, &dir.join("b.wav"), &zero);
    assert!(a.deesser.is_none() && b.deesser.is_none());
    assert_eq!(
        std::fs::read(dir.join("a.wav")).unwrap(),
        std::fs::read(dir.join("b.wav")).unwrap()
    );
}
