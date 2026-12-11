//! Enthallung in der Gesamtkette: Erkennung, Zu- und Abschalten, Report.

use tiu_audio_leveler_io::SampleFormat;
use tiu_audio_leveler_pipeline::{
    CancelToken, DenoiseEngine, DereverbMode, FileReport, JobOptions, NoProgress, Settings,
    process_file,
};
use tiu_audio_leveler_testkit::{
    SpeechSignal, convolve, gap_to_active_db, read_wav, srr_db, synth_rir, synth_speech, temp_dir,
    write_wav,
};

const RATE: u32 = 48_000;

fn base() -> Settings {
    let mut s = Settings::default();
    // Die Enthallung wird isoliert geprüft, ohne die KI-Rauschminderung davor.
    s.denoise.engine = DenoiseEngine::Spectral;
    s.highpass.enabled = false;
    s.compressor.enabled = false;
    s
}

struct Run {
    out: Vec<f32>,
    report: FileReport,
}

fn run(name: &str, input: &[f32], s: &Settings) -> Run {
    let dir = temp_dir(name);
    let inp = dir.join("in.wav");
    let out = dir.join("out.wav");
    write_wav(&inp, RATE, SampleFormat::Int24, &vec![input.to_vec()]);
    let report = process_file(
        &inp,
        &out,
        s,
        &JobOptions::default(),
        0,
        &NoProgress,
        &CancelToken::new(),
    )
    .unwrap();
    Run {
        out: read_wav(&out).1.remove(0),
        report,
    }
}

fn speech(secs: f64, seed: u64) -> SpeechSignal {
    synth_speech(RATE, secs, 120.0, -23.0, seed)
}

fn with_dereverb(mut s: Settings) -> Settings {
    s.dereverb.enabled = true;
    s
}

#[test]
fn reverberant_file_is_detected_and_reduced() {
    let sp = speech(60.0, 7);
    let wet = convolve(&sp.samples, &synth_rir(RATE, 0.7, 0.0, 11));
    let off = run("derev_wet_off", &wet, &base());
    let on = run("derev_wet_on", &wet, &with_dereverb(base()));
    assert!(off.report.dereverb.is_none());
    let r = on.report.dereverb.as_ref().expect("Report der Enthallung");
    let t60 = r.t60_s.expect("T60 erkannt");
    assert!((0.45..1.0).contains(&t60), "T60 {t60}");
    assert!(r.active_fraction > 0.6, "aktiv {:.2}", r.active_fraction);
    assert_eq!(on.out.len(), wet.len(), "Länge bleibt gleich");
    let gap_off = gap_to_active_db(&off.out, &sp.active, RATE, 100.0);
    let gap_on = gap_to_active_db(&on.out, &sp.active, RATE, 100.0);
    assert!(
        gap_on < gap_off - 3.0,
        "Hallfahne in Pausen: {gap_off:.1} → {gap_on:.1} dB"
    );
}

#[test]
fn dry_file_is_left_alone() {
    let sp = speech(60.0, 7);
    let off = run("derev_dry_off", &sp.samples, &base());
    let on = run("derev_dry_on", &sp.samples, &with_dereverb(base()));
    let r = on.report.dereverb.as_ref().expect("Report");
    assert!(r.active_fraction < 0.05, "aktiv {:.2}", r.active_fraction);
    let same = srr_db(&off.out, &on.out);
    assert!(same > 40.0, "trockenes Material verändert: {same:.1} dB");
}

#[test]
fn works_without_denoise_and_in_always_mode() {
    let sp = speech(40.0, 3);
    let wet = convolve(&sp.samples, &synth_rir(RATE, 0.6, 0.0, 5));
    let mut s = with_dereverb(base());
    s.denoise.enabled = false;
    s.dereverb.mode = DereverbMode::Always;
    let always = run("derev_always", &wet, &s);
    let r = always.report.dereverb.as_ref().expect("Report");
    assert_eq!(r.mode, "always");
    assert!((r.active_fraction - 1.0).abs() < 1e-9);
    s.dereverb.enabled = false;
    let off = run("derev_always_off", &wet, &s);
    let gap_off = gap_to_active_db(&off.out, &sp.active, RATE, 100.0);
    let gap_on = gap_to_active_db(&always.out, &sp.active, RATE, 100.0);
    assert!(gap_on < gap_off - 3.0, "{gap_off:.1} → {gap_on:.1} dB");
}

#[test]
fn amount_zero_matches_disabled() {
    let sp = speech(30.0, 9);
    let wet = convolve(&sp.samples, &synth_rir(RATE, 0.7, 0.0, 5));
    let mut s = with_dereverb(base());
    s.dereverb.amount = 0.0;
    let zero = run("derev_zero", &wet, &s);
    let off = run("derev_zero_off", &wet, &base());
    let same = srr_db(&off.out, &zero.out);
    assert!(same > 60.0, "Stärke 0 verändert das Signal: {same:.1} dB");
}

#[test]
fn overshoot_reduces_more_than_full_strength() {
    let sp = speech(40.0, 3);
    let wet = convolve(&sp.samples, &synth_rir(RATE, 0.7, 0.0, 5));
    let gap = |amount: f64, tag: &str| {
        let mut s = with_dereverb(base());
        s.dereverb.amount = amount;
        let r = run(tag, &wet, &s);
        gap_to_active_db(&r.out, &sp.active, RATE, 100.0)
    };
    let g100 = gap(1.0, "derev_a100");
    let g130 = gap(1.3, "derev_a130");
    assert!(
        g130 < g100 - 0.3,
        "100 %: {g100:.1} dB, 130 %: {g130:.1} dB"
    );
}
