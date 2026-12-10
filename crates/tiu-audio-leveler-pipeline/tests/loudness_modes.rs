//! Akzeptanztests B11: Messart (Dialog, RMS), Dual-Mono, Obergrenze „Auto“.

use std::path::Path;
use tiu_audio_leveler_io::SampleFormat;
use tiu_audio_leveler_pipeline::{
    BitDepth, CancelToken, DitherMode, FileReport, JobOptions, LoudnessMeasure, NoProgress,
    OutputFormat, Settings, process_file,
};
use tiu_audio_leveler_testkit::{mix, read_wav, speechlike, temp_dir, white_noise, write_wav};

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

/// Nur Normalisierung, ohne Limiter, damit der Messwert genau trifft.
fn only_loudness() -> Settings {
    let mut s = Settings::default();
    for key in [
        "hum",
        "highpass",
        "denoise",
        "knock",
        "leveler",
        "gate",
        "compressor",
        "limiter",
    ] {
        s.set_value(&format!("{key}.enabled"), false.into())
            .unwrap();
    }
    s.output.bit_depth = BitDepth::F32;
    s.output.dither = DitherMode::Off;
    s
}

fn speech(dir: &Path, name: &str, ch: usize) -> std::path::PathBuf {
    let s = speechlike(48_000, ch, -30.0, 20.0, 5);
    let n = white_noise(48_000, ch, -65.0, 20.0, 9);
    let path = dir.join(name);
    write_wav(&path, 48_000, SampleFormat::Float32, &mix(&s, &n, 0.0));
    path
}

#[test]
fn rms_target_is_hit_and_reported() {
    let dir = temp_dir("b11-rms");
    let input = speech(&dir, "in.wav", 1);
    let mut s = only_loudness();
    s.loudness.measure = LoudnessMeasure::Rms;
    s.loudness.target_rms_dbfs = -20.0;
    let out = dir.join("out.wav");
    let r = run(&input, &out, &s);
    let y = read_wav(&out).1.remove(0);
    let rms = 10.0 * (y.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / y.len() as f64).log10();
    assert!((rms + 20.0).abs() < 0.05, "RMS {rms:.3} dBFS");
    let n = r.normalization.expect("Bericht");
    assert_eq!(n.measure, "rms");
    assert!((n.target + 20.0).abs() < 1e-9);
    assert!((n.after.unwrap() + 20.0).abs() < 0.05);
}

#[test]
fn dialog_ignores_non_speech_but_hits_target() {
    use tiu_audio_leveler_testkit::synth_speech;
    let dir = temp_dir("b11-dialog");
    // 15 s Sprache, danach 8 s laute Geräuschkulisse („Musik“).
    let sp = synth_speech(48_000, 15.0, 140.0, -28.0, 3);
    let mut x = sp.samples.clone();
    let speech_len = x.len();
    x.extend(white_noise(48_000, 1, -12.0, 8.0, 4).remove(0));
    let input = dir.join("in.wav");
    write_wav(&input, 48_000, SampleFormat::Float32, &vec![x]);

    let mut d = only_loudness();
    d.loudness.measure = LoudnessMeasure::Dialog;
    d.loudness.target_lufs = -19.0;
    let mut g = only_loudness();
    g.loudness.target_lufs = -19.0;
    let rd = run(&input, &dir.join("d.wav"), &d);
    run(&input, &dir.join("g.wav"), &g);
    let n = rd.normalization.expect("Bericht");
    assert_eq!(n.measure, "dialog", "{:?}", rd.warnings);
    assert!((n.after.unwrap() + 19.0).abs() < 0.5, "{n:?}");

    let level = |name: &str| {
        let y = read_wav(&dir.join(name)).1.remove(0);
        let s = &y[..speech_len];
        10.0 * (s.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / s.len() as f64).log10()
    };
    // Dialog-Messung lässt die Sprache lauter als die Gesamtmessung, weil die
    // laute Geräuschkulisse bei „integrated“ mitzählt.
    assert!(
        level("d.wav") > level("g.wav") + 2.0,
        "{} {}",
        level("d.wav"),
        level("g.wav")
    );
}

#[test]
fn dual_mono_lowers_mono_by_3_lu_and_leaves_stereo() {
    let dir = temp_dir("b11-dual");
    let mono = speech(&dir, "m.wav", 1);
    let stereo = speech(&dir, "s.wav", 2);
    let mut plain = only_loudness();
    plain.loudness.target_lufs = -16.0;
    let mut dual = plain.clone();
    dual.loudness.dual_mono = true;
    let a = run(&mono, &dir.join("a.wav"), &plain);
    let b = run(&mono, &dir.join("b.wav"), &dual);
    let la = a.loudness_out.unwrap().integrated_lufs.unwrap();
    let lb = b.loudness_out.unwrap().integrated_lufs.unwrap();
    assert!((la + 16.0).abs() < 0.1, "{la}");
    assert!((la - lb - 3.01).abs() < 0.1, "{la} {lb}");
    let c = run(&stereo, &dir.join("c.wav"), &dual);
    let lc = c.loudness_out.unwrap().integrated_lufs.unwrap();
    assert!((lc + 16.0).abs() < 0.1, "Stereo unberührt: {lc}");
}

#[test]
fn automatic_ceiling_follows_the_format() {
    let s = Settings::default();
    let mut l = s.limiter.clone();
    l.ceiling_auto = true;
    let mut out = s.output.clone();
    out.format = OutputFormat::Wav;
    assert_eq!(l.ceiling(&out), -1.0);
    out.format = OutputFormat::Mp3;
    out.bitrate_kbps = 192;
    assert_eq!(l.ceiling(&out), -1.5);
    out.bitrate_kbps = 96;
    assert_eq!(l.ceiling(&out), -2.0);
    l.ceiling_auto = false;
    l.ceiling_dbtp = -0.3;
    assert_eq!(l.ceiling(&out), -0.3);
}

#[test]
fn automatic_ceiling_is_applied_to_the_output() {
    let dir = temp_dir("b11-ceiling");
    let input = speech(&dir, "in.wav", 1);
    let mut s = only_loudness();
    s.limiter.enabled = true;
    s.loudness.target_lufs = -8.0;
    s.limiter.ceiling_auto = true;
    s.output.format = OutputFormat::Opus;
    s.output.bitrate_kbps = 64;
    let r = run(&input, &dir.join("o.opus"), &s);
    let tp = r.loudness_out.unwrap().true_peak_dbtp.unwrap();
    assert!(tp <= -1.9, "True Peak {tp}");
}
