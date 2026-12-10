//! Andere Eingabe- und Ausgabeformate durch die ganze Kette.

use std::path::{Path, PathBuf};
use tiu_audio_leveler_io::open_source;
use tiu_audio_leveler_pipeline::{
    CancelToken, FileReport, JobOptions, NoProgress, OutputFormat, Settings, process_file,
};

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("tiu-formats-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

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

#[test]
fn flac_and_mp3_output_hit_the_target_and_leave_no_leftovers() {
    let d = dir("out");
    let input = d.join("talk.wav");
    tiu_audio_leveler_testkit::write_wav(
        &input,
        48_000,
        tiu_audio_leveler_io::SampleFormat::Int24,
        &tiu_audio_leveler_testkit::speechlike(48_000, 2, -26.0, 12.0, 5),
    );
    for (format, channels, mono) in [(OutputFormat::Flac, 2, false), (OutputFormat::Mp3, 1, true)] {
        let mut s = spectral();
        s.output.format = format;
        s.output.mono = mono;
        let output = d.join(format!("out.{}", format.extension()));
        let report = run(&input, &output, &s);
        let lufs = report.loudness_out.unwrap().integrated_lufs.unwrap();
        assert!((lufs + 16.0).abs() < 0.6, "{lufs}");
        let src = open_source(&output).unwrap();
        assert_eq!(src.spec().channels, channels);
        assert_eq!(
            src.total_frames(),
            report.input.frames,
            "{format:?} {:?}",
            src.warnings()
        );
        // Die Ausgabe ist selbst wieder eine gültige Eingabe.
        let again = run(&output, &d.join("again.wav"), &spectral());
        assert_eq!(again.input.frames, report.input.frames);
    }
    let leftovers: Vec<_> = std::fs::read_dir(&d)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.contains("partial") || n.contains("render"))
        .collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");
    std::fs::remove_dir_all(d).unwrap();
}

fn samples(path: &Path) -> Vec<f32> {
    let mut src = open_source(path).unwrap();
    let mut buf = vec![Vec::new(); src.spec().channels as usize];
    let mut mono = Vec::new();
    while src.read(&mut buf, 4096).unwrap() > 0 {
        mono.extend_from_slice(&buf[0]);
    }
    mono
}

/// Verschiebung in Samples, bei der `x` am besten zu `reference` passt.
fn offset(reference: &[f32], x: &[f32], at: usize) -> i64 {
    const WINDOW: usize = 12_000;
    const REACH: i64 = 2_500;
    (-REACH..=REACH)
        .max_by(|&a, &b| {
            let score = |lag: i64| -> f64 {
                let from = (at as i64 + lag) as usize;
                let y = &x[from..from + WINDOW];
                let dot: f64 = reference[at..at + WINDOW]
                    .iter()
                    .zip(y)
                    .map(|(&r, &v)| r as f64 * v as f64)
                    .sum();
                dot / y.iter().map(|&v| (v as f64).powi(2)).sum::<f64>().sqrt()
            };
            score(a).total_cmp(&score(b))
        })
        .unwrap()
}

/// Lauteste Stelle zwischen `from` und `to`; in Pausen gäbe es nichts zu messen.
fn loudest(x: &[f32], from: usize, to: usize) -> usize {
    let energy = |at: usize| -> f32 { x[at..at + 12_000].iter().map(|v| v * v).sum() };
    (from..to)
        .step_by(6_000)
        .max_by(|&a, &b| energy(a).total_cmp(&energy(b)))
        .unwrap()
}

/// Bild und Ton müssen synchron bleiben: Jede Ausgabe ist gleich lang wie die
/// Eingabe und liegt auf dem Sample genau, mit der ganzen Verarbeitungskette.
/// M4A wird nur geprüft, wenn `ffmpeg` installiert ist.
#[test]
fn every_output_format_stays_in_sync_with_the_input() {
    let d = dir("sync");
    for rate in [44_100, 48_000, 96_000] {
        let input = d.join(format!("in{rate}.wav"));
        tiu_audio_leveler_testkit::write_wav(
            &input,
            rate,
            tiu_audio_leveler_io::SampleFormat::Int24,
            &tiu_audio_leveler_testkit::speechlike(rate, 2, -26.0, 12.0, 11),
        );
        let reference = samples(&input);
        for format in [
            OutputFormat::Wav,
            OutputFormat::Flac,
            OutputFormat::Mp3,
            OutputFormat::M4a,
            OutputFormat::Opus,
        ] {
            let mut s = spectral();
            s.output.format = format;
            if s.output.check_available().is_err() {
                continue;
            }
            let output = d.join(format!("out{rate}.{}", format.extension()));
            let report = run(&input, &output, &s);
            // Die Prüfung nach dem Export darf nichts gefunden haben.
            assert!(
                !report.warnings.iter().any(|w| w.contains("synchron")),
                "{format:?} {rate}: {:?}",
                report.warnings
            );
            let x = samples(&output);
            // MP3 kann höchstens 48 kHz, Opus läuft immer mit 48 kHz.
            let out_rate = open_source(&output).unwrap().spec().sample_rate;
            let expected = reference.len() as f64 * out_rate as f64 / rate as f64;
            assert!(
                (x.len() as f64 - expected).abs() <= 1.0,
                "{format:?} {rate}: Länge {} statt {expected}",
                x.len()
            );
            if out_rate != rate {
                continue;
            }
            let third = (reference.len() - 15_000) / 3;
            for part in 0..3 {
                let at = loudest(&reference, 3_000 + part * third, 3_000 + (part + 1) * third);
                let lag = offset(&reference, &x, at);
                assert_eq!(lag, 0, "{format:?} {rate} bei Sample {at}");
            }
        }
    }
    std::fs::remove_dir_all(d).unwrap();
}

/// Die Testsignale sind künstlich; die KI würde sie als Rauschen entfernen.
fn spectral() -> tiu_audio_leveler_pipeline::Settings {
    let mut s = tiu_audio_leveler_pipeline::Settings::default();
    s.denoise.engine = tiu_audio_leveler_pipeline::DenoiseEngine::Spectral;
    s
}
