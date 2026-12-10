//! Akzeptanztests B2: KI-Rauschminderung (DeepFilterNet3) als Vorstufe.
//! Die Ergebnisse sind nicht bitgleich zwischen Plattformen, daher nur
//! Toleranzprüfungen (Länge, Zeitbezug, Pegel).

use std::path::Path;
use tiu_audio_leveler_io::SampleFormat;
use tiu_audio_leveler_pipeline::{
    BitDepth, CancelToken, DenoiseEngine, DitherMode, FileReport, JobOptions, NoProgress, Settings,
    process_file,
};
use tiu_audio_leveler_testkit::{mix, read_wav, speechlike, temp_dir, white_noise, write_wav};

fn only_ai() -> Settings {
    let mut s = Settings::default();
    for key in [
        "hum",
        "highpass",
        "knock",
        "leveler",
        "gate",
        "compressor",
        "deesser",
        "loudness",
        "limiter",
    ] {
        s.set_value(&format!("{key}.enabled"), false.into())
            .unwrap();
    }
    s.denoise.engine = DenoiseEngine::Ai;
    s.output.bit_depth = BitDepth::F32;
    s.output.dither = DitherMode::Off;
    s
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

fn rms_db(x: &[f32]) -> f64 {
    10.0 * (x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / x.len() as f64).log10()
}

#[test]
fn pure_noise_is_removed_and_length_kept() {
    for rate in [48_000u32, 44_100] {
        let dir = temp_dir("b2-noise");
        let noise = white_noise(rate, 2, -45.0, 6.0, 3);
        let input = dir.join("in.wav");
        write_wav(&input, rate, SampleFormat::Float32, &noise);
        let out = dir.join("out.wav");
        let r = run(&input, &out, &only_ai());
        let (spec, y) = read_wav(&out);
        assert_eq!(spec.sample_rate, rate);
        assert_eq!(y.len(), 2);
        assert_eq!(y[0].len(), noise[0].len(), "gleiche Länge bei {rate} Hz");
        // Die ersten Zehntelsekunden dürfen einschwingen; danach deutlich leiser.
        let tail = &y[0][rate as usize..];
        assert!(
            rms_db(tail) < -45.0 - 12.0,
            "Rauschen nur auf {:.1} dBFS gesenkt",
            rms_db(tail)
        );
        let ai = r.ai_denoise.expect("Bericht");
        assert_eq!(ai.model, "DeepFilterNet3");
        assert_eq!(ai.resampled, rate != 48_000);
        assert!(r.denoise.is_none());
    }
}

#[test]
fn output_stays_time_aligned() {
    for rate in [48_000u32, 44_100] {
        let dir = temp_dir("b2-align");
        let s = speechlike(rate, 1, -25.0, 8.0, 11);
        let n = white_noise(rate, 1, -60.0, 8.0, 5);
        let data = mix(&s, &n, 0.0);
        let input = dir.join("in.wav");
        write_wav(&input, rate, SampleFormat::Float32, &data);
        let out = dir.join("out.wav");
        run(&input, &out, &only_ai());
        let y = read_wav(&out).1.remove(0);
        let x = &data[0];
        assert_eq!(x.len(), y.len());
        let corr = |lag: i64| {
            let (mut sxy, mut sxx, mut syy) = (0.0f64, 0.0f64, 0.0f64);
            for i in 1000..x.len() - 1000 {
                let j = (i as i64 + lag) as usize;
                sxy += x[i] as f64 * y[j] as f64;
                sxx += (x[i] as f64).powi(2);
                syy += (y[j] as f64).powi(2);
            }
            sxy / (sxx * syy).sqrt()
        };
        let best = (-120i64..=120)
            .max_by(|a, b| corr(*a).total_cmp(&corr(*b)))
            .unwrap();
        assert!(best.abs() <= 1, "Versatz {best} Samples bei {rate} Hz");
    }
}

#[test]
fn spectral_engine_unchanged_and_no_ai_report() {
    let dir = temp_dir("b2-off");
    let noise = white_noise(48_000, 1, -45.0, 3.0, 3);
    let input = dir.join("in.wav");
    write_wav(&input, 48_000, SampleFormat::Float32, &noise);
    let mut s = only_ai();
    s.denoise.engine = DenoiseEngine::Spectral;
    let r = run(&input, &dir.join("out.wav"), &s);
    assert!(r.ai_denoise.is_none());
}

/// Die KI senkt Brummen nur teilweise; erkannt wird es daher im Original, vor
/// der KI, und der Brummfilter läuft danach (Befund nach 0.5.0).
#[test]
fn hum_is_detected_before_the_ai_and_reported() {
    let dir = temp_dir("b2-hum");
    let rate = 48_000u32;
    let voice = speechlike(rate, 1, -20.0, 16.0, 5);
    let noise = tiu_audio_leveler_testkit::pink_noise(rate, 1, -46.0, 16.0, 9);
    let sine = tiu_audio_leveler_testkit::sine;
    let hum = mix(
        &mix(
            &sine(rate, 1, 50.0, -34.0, 16.0),
            &sine(rate, 1, 100.0, -40.0, 16.0),
            0.0,
        ),
        &sine(rate, 1, 150.0, -44.0, 16.0),
        0.0,
    );
    let x = mix(&mix(&voice, &noise, 0.0), &hum, 0.0);
    let input = dir.join("in.wav");
    write_wav(&input, rate, SampleFormat::Float32, &x);
    let mut s = only_ai();
    s.set_value("hum.enabled", true.into()).unwrap();
    let r = run(&input, &dir.join("out.wav"), &s);
    assert!(r.ai_denoise.is_some(), "KI lief nicht");
    let hum = r.hum.expect("Brummen im Bericht");
    assert_eq!(hum.base_hz, 50);
}

#[test]
fn ai_mode_is_settable_and_full_mode_keeps_more_in_pauses() {
    use tiu_audio_leveler_pipeline::AiMode;
    let mut s = only_ai();
    s.set_value("denoise.ai_mode", "gain-only".into()).unwrap();
    assert_eq!(s.denoise.ai_mode, AiMode::GainOnly);
    assert!(s.set_value("denoise.ai_mode", "nope".into()).is_err());

    // Nur Rauschen: „auto“ setzt die Maske auf null, „full“ nie.
    let dir = temp_dir("b2-mode");
    let noise = white_noise(48_000, 1, -45.0, 6.0, 5);
    let input = dir.join("in.wav");
    write_wav(&input, 48_000, SampleFormat::Float32, &noise);
    let level = |mode: AiMode| {
        let mut s = only_ai();
        s.denoise.ai_mode = mode;
        let out = dir.join(format!("out-{mode:?}.wav"));
        let _ = run(&input, &out, &s);
        let y = read_wav(&out).1.remove(0);
        rms_db(&y)
    };
    let auto = level(AiMode::Auto);
    let full = level(AiMode::Full);
    assert!(
        full > auto + 3.0,
        "full {full:.1} dB sollte deutlich mehr Rauschen lassen als auto {auto:.1} dB"
    );
}
