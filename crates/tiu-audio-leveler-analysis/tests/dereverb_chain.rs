//! Gesamtkette: Hall erkennen (Pass 1) → Dereverb steuern (Pass 2), gemessen an
//! synthetischer Sprache mit bekannter Raumimpulsantwort.

use tiu_audio_leveler_analysis::{
    ReverbAnalysis, ReverbAnalyzer, ReverbParams, ReverbTimeline, TimelineParams,
};
use tiu_audio_leveler_dsp::{DereverbParams, SpectralDereverb, StftEngine};
use tiu_audio_leveler_testkit::{
    SpeechSignal, convolve, early_part, gap_to_active_db, srr_db, synth_rir, synth_speech,
};

const RATE: u32 = 48_000;
const N: usize = 2048;

fn analyze(x: &[f32]) -> ReverbAnalysis {
    let mut eng = StftEngine::new(1, N, false);
    let hop_s = eng.hop() as f64 / RATE as f64;
    let mut an = ReverbAnalyzer::new(RATE, N, hop_s, ReverbParams::default());
    eng.process(&[x.to_vec()], x.len(), &mut [], |f| an.push(f.spectra));
    an.finish()
}

/// `fixed`: feste (t60, amount) statt Detektor, für Vergleiche.
fn dereverb(x: &[f32], tl: &ReverbTimeline, drr_db: f64) -> Vec<f32> {
    dereverb_with(
        x,
        tl,
        DereverbParams {
            drr_db,
            ..Default::default()
        },
    )
}

fn dereverb_with(x: &[f32], tl: &ReverbTimeline, params: DereverbParams) -> Vec<f32> {
    let mut eng = StftEngine::new(1, N, true);
    let hop_s = eng.hop() as f64 / RATE as f64;
    let mut dr = SpectralDereverb::new(1, eng.bins(), hop_s, params);
    let mut input = x.to_vec();
    input.extend(std::iter::repeat_n(0.0, N));
    let mut out = vec![Vec::new()];
    eng.process(&[input.clone()], input.len(), &mut out, |f| {
        let k = f.index as usize;
        dr.set_t60(tl.t60_at(k).max(0.1), hop_s);
        dr.set_amount(tl.amount_at(k));
        dr.process(f.spectra);
    });
    out[0][N..N + x.len()].to_vec()
}

fn speech(secs: f64, seed: u64) -> SpeechSignal {
    synth_speech(RATE, secs, 120.0, -23.0, seed)
}

fn rms_db(x: &[f32], active: &[(usize, usize)]) -> f64 {
    let (mut s, mut n) = (0f64, 0usize);
    for &(a, b) in active {
        for v in &x[a..b.min(x.len())] {
            s += (*v as f64).powi(2);
            n += 1;
        }
    }
    10.0 * (s / n.max(1) as f64).log10()
}

struct Row {
    srr_in: f64,
    srr_out: f64,
    gap_in: f64,
    gap_out: f64,
    level_change: f64,
    t60: f64,
    amount: f64,
}

fn run_room(t60: f64, drr: f64, assumed_drr: f64) -> Row {
    let s = speech(60.0, 7);
    let h = synth_rir(RATE, t60, drr, 11);
    let wet = convolve(&s.samples, &h);
    let target = convolve(&s.samples, &early_part(&h, RATE, 50.0));
    let a = analyze(&wet);
    let tp = TimelineParams::default();
    let tl = a.timeline(&tp);
    let out = dereverb(&wet, &tl, assumed_drr);
    // Anfang auslassen (Einschwingen der Schätzung).
    let from = RATE as usize * 3;
    Row {
        srr_in: srr_db(&target[from..], &wet[from..]),
        srr_out: srr_db(&target[from..], &out[from..]),
        gap_in: gap_to_active_db(&wet, &s.active, RATE, 100.0),
        gap_out: gap_to_active_db(&out, &s.active, RATE, 100.0),
        level_change: rms_db(&out, &s.active) - rms_db(&wet, &s.active),
        t60: tl.t60_at(tl.t60.len() * tl.step_frames / 2),
        amount: tl.amount_at(tl.t60.len() * tl.step_frames / 2),
    }
}

/// Messtabelle zum Nachlesen: `cargo test -p tiu-audio-leveler-analysis --test dereverb_chain -- --ignored --nocapture`
#[test]
#[ignore]
fn print_room_table() {
    for (t60, drr) in [(0.3, 0.0), (0.6, 0.0), (0.6, -6.0), (0.6, 6.0), (1.0, 0.0)] {
        let r = run_room(t60, drr, -3.0);
        println!(
            "T60 {t60} DRR {drr:+}: erkannt {:.2} s, Stärke {:.2} | SRR {:+.1} → {:+.1} dB | Lücke/aktiv {:+.1} → {:+.1} dB | Pegel aktiv {:+.1} dB",
            r.t60, r.amount, r.srr_in, r.srr_out, r.gap_in, r.gap_out, r.level_change
        );
    }
}

#[test]
fn dry_speech_is_left_alone() {
    let s = speech(60.0, 7);
    let a = analyze(&s.samples);
    let tl = a.timeline(&TimelineParams::default());
    assert!(
        tl.amount.iter().all(|v| *v < 0.05),
        "trockenes Material darf keine Stärke bekommen: max {:?}",
        tl.amount.iter().cloned().fold(0.0f32, f32::max)
    );
    let out = dereverb(&s.samples, &tl, -3.0);
    let err = srr_db(&s.samples, &out);
    assert!(err > 50.0, "Durchlass nicht transparent: {err:.1} dB");
}

#[test]
fn reverberant_room_is_detected_and_reduced() {
    let r = run_room(0.6, 0.0, -3.0);
    assert!((0.45..0.9).contains(&r.t60), "T60 erkannt: {:.2}", r.t60);
    assert!(r.amount > 0.8, "Stärke {:.2}", r.amount);
    assert!(
        r.srr_out > r.srr_in + 0.5,
        "SRR {:.1} → {:.1}",
        r.srr_in,
        r.srr_out
    );
    assert!(
        r.gap_out < r.gap_in - 5.0,
        "Lücke {:.1} → {:.1}",
        r.gap_in,
        r.gap_out
    );
    assert!(
        r.level_change > -3.0,
        "Sprachpegel {:+.1} dB",
        r.level_change
    );
}

#[test]
fn long_reverb_is_detected_with_full_strength() {
    let r = run_room(1.0, 0.0, -3.0);
    assert!((0.7..1.3).contains(&r.t60), "T60 erkannt: {:.2}", r.t60);
    assert!(r.amount > 0.8, "Stärke {:.2}", r.amount);
    assert!(
        r.srr_out > r.srr_in + 1.0,
        "SRR {:.1} → {:.1}",
        r.srr_in,
        r.srr_out
    );
}

#[test]
fn mild_room_gets_reduced_strength() {
    let r = run_room(0.3, 0.0, -3.0);
    assert!(r.amount < 0.5, "Stärke {:.2}", r.amount);
    assert!(
        r.srr_out >= r.srr_in - 0.2,
        "darf nicht verschlechtern: {:.1} → {:.1}",
        r.srr_in,
        r.srr_out
    );
}

#[test]
fn switches_on_when_room_changes() {
    let a = speech(40.0, 3);
    let b = speech(40.0, 5);
    let h = synth_rir(RATE, 0.8, 0.0, 21);
    let mut x = a.samples.clone();
    x.extend(convolve(&b.samples, &h));
    let tl = analyze(&x).timeline(&TimelineParams::default());
    let frames = tl.amount.len() * tl.step_frames;
    let early = tl.amount_at(frames / 8);
    let late = tl.amount_at(frames * 7 / 8);
    assert!(early < 0.1, "trockener Teil: {early:.2}");
    assert!(late > 0.8, "halliger Teil: {late:.2}");
}

#[test]
fn processing_is_deterministic() {
    let s = speech(20.0, 9);
    let wet = convolve(&s.samples, &synth_rir(RATE, 0.7, 0.0, 5));
    let tl = analyze(&wet).timeline(&TimelineParams::default());
    assert_eq!(dereverb(&wet, &tl, -3.0), dereverb(&wet, &tl, -3.0));
}
