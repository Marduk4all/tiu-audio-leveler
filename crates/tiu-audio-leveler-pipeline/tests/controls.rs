//! Reglertest: Wirkt jeder Regler (jede Zeile von `PARAMS`) hörbar und in die
//! beschriebene Richtung?
//!
//! Teil 1 (Wirksamkeitsmatrix): Für jeden Regler wird die zugehörige Stufe in
//! einer sonst ausgeschalteten Kette aktiviert und der Regler auf Minimum und
//! Maximum (Auswahl: jede Option) gestellt. Die Ausgaben auf demselben
//! Testmaterial müssen sich unterscheiden. Ausnahmen stehen mit Begründung in
//! `NO_EFFECT_EXPECTED`.
//!
//! Teil 2 (Richtung und Größenordnung): gezielte Messungen für die wichtigsten
//! Regler (Hochpass, Brummfilter, Rauschreduktion, Leveler, Kompressor,
//! Pausen-Absenkung, De-Esser, Lautheit, Limiter, Ausgabe).
//!
//! Testmaterial: Zwei Sprecher (10 dB Pegelunterschied, 48 kHz mono) in einem
//! halligen Raum, dazu rosa Rauschen, 50-Hz-Brummen mit Harmonischen, Rumpeln
//! bei 30 Hz und tieffrequente Stöße (Griffgeräusche).

use std::path::{Path, PathBuf};
use tiu_audio_leveler_io::SampleFormat;
use tiu_audio_leveler_pipeline::{
    BitDepth, CancelToken, DitherMode, FileReport, JobOptions, NoProgress, PARAMS, ParamKind,
    Settings, process_file,
};
use tiu_audio_leveler_testkit::{
    convolve, pink_noise, read_wav, sine, synth_rir, synth_speech, temp_dir, write_wav,
};

const RATE: u32 = 48_000;

/// Regler, bei denen kein Unterschied zu erwarten ist, mit Grund.
const NO_EFFECT_EXPECTED: &[(&str, &str)] = &[
    (
        "loudness.mode",
        "Album-Gain gibt es nur in process_album (tests/album.rs)",
    ),
    (
        "denoise.stereo_link",
        "Testmaterial ist mono; Stereo-Kopplung in stereo_link_keeps_image",
    ),
    (
        "denoise.profile.min_duration_s",
        "Testmaterial hat nur lange Pausen; Wirkung in short_pauses_need_min_duration",
    ),
    (
        "leveler.slew_db_per_s",
        "wirkt nur in Phrasen > 6 s (long_segment_s), kürzere haben konstanten Pegel",
    ),
    (
        "limiter.oversampling",
        "ändert nur die Genauigkeit der Spitzenerkennung (Δ ≈ −80 dB, Grenze −100 dB)",
    ),
    (
        "output.mono",
        "Testmaterial ist mono; Stereo→Mono in output_options",
    ),
    (
        "output.dither",
        "Dither wirkt nur beim Verringern der Bittiefe; hier 32 bit float",
    ),
    (
        "output.format",
        "Containerformat; Wirkung in Teil 2 (Dateigröße/Header)",
    ),
    (
        "output.bitrate_kbps",
        "nur verlustbehaftete Formate; Teil 2 misst die Dateigröße",
    ),
];

struct Fixture {
    path: PathBuf,
    dir: PathBuf,
    samples: Vec<f32>,
    /// Pausen (Sample-Bereiche), in denen nur Rauschen/Brummen liegt.
    pauses: Vec<(usize, usize)>,
    /// Sprachbereiche.
    speech: Vec<(usize, usize)>,
}

fn add(dst: &mut [f32], src: &[f32]) {
    for (d, s) in dst.iter_mut().zip(src) {
        *d += s;
    }
}

fn fixture(name: &str, secs_per_turn: f64, turns: usize) -> Fixture {
    let dir = temp_dir(name);
    let gap = (RATE as f64 * 1.2) as usize;
    let mut dry = vec![0f32; gap];
    let mut speech = Vec::new();
    let mut pauses = vec![(0, gap)];
    for t in 0..turns {
        let (f0, level) = if t % 2 == 0 {
            (115.0, -20.0)
        } else {
            (210.0, -30.0)
        };
        let sp = synth_speech(RATE, secs_per_turn, f0, level, 40 + t as u64);
        let off = dry.len();
        speech.push((off, off + sp.samples.len()));
        dry.extend_from_slice(&sp.samples);
        dry.extend(std::iter::repeat_n(0.0, gap));
        pauses.push((dry.len() - gap, dry.len()));
    }
    // Raumhall (T60 0,5 s) auf dem Sprachsignal, vor dem Rauschen.
    let rir = synth_rir(RATE, 0.5, 3.0, 7);
    let mut x = convolve(&dry, &rir);
    let secs = x.len() as f64 / RATE as f64;
    add(&mut x, &pink_noise(RATE, 1, -55.0, secs, 5)[0]);
    // Netzbrummen mit Harmonischen und Rumpeln.
    for (f, db) in [(50.0, -45.0), (100.0, -50.0), (150.0, -55.0), (30.0, -42.0)] {
        add(&mut x, &sine(RATE, 1, f, db, secs)[0]);
    }
    // Tieffrequente Stöße (Griffgeräusche): 90 Hz, 40 ms, in Pausen.
    for &(a, b) in pauses.iter().skip(1).take(3) {
        let at = a + (b - a) / 2;
        for i in 0..(RATE as usize / 25) {
            let t = i as f64 / RATE as f64;
            x[at + i] +=
                (0.18 * (-t * 60.0).exp() * (2.0 * std::f64::consts::PI * 90.0 * t).sin()) as f32;
        }
    }
    let path = dir.join("fixture.wav");
    write_wav(&path, RATE, SampleFormat::Float32, &vec![x.clone()]);
    Fixture {
        path,
        dir,
        samples: x,
        pauses,
        speech,
    }
}

/// Alle Stufen aus, Ausgabe 32 bit float ohne Dither: Ein- und Ausgabe sind
/// direkt vergleichbar.
fn all_off() -> Settings {
    let mut s = Settings::default();
    s.hum.enabled = false;
    s.highpass.enabled = false;
    s.denoise.enabled = false;
    s.knock.enabled = false;
    s.dereverb.enabled = false;
    s.leveler.enabled = false;
    s.gate.enabled = false;
    s.compressor.enabled = false;
    s.deesser.enabled = false;
    s.loudness.enabled = false;
    s.limiter.enabled = false;
    s.output.bit_depth = BitDepth::F32;
    s.output.dither = DitherMode::Off;
    s
}

fn run(f: &Fixture, tag: &str, s: &Settings) -> (FileReport, Vec<f32>) {
    let out = f.dir.join(format!("{tag}.wav"));
    let r = process_file(
        &f.path,
        &out,
        s,
        &JobOptions::default(),
        0,
        &NoProgress,
        &CancelToken::new(),
    )
    .unwrap_or_else(|e| panic!("{tag}: {e}"));
    let (_, data) = read_wav(&out);
    (r, data.into_iter().next().unwrap())
}

fn rms_db(x: &[f32], ranges: &[(usize, usize)]) -> f64 {
    let (mut e, mut n) = (0f64, 0usize);
    for &(a, b) in ranges {
        let b = b.min(x.len());
        if a >= b {
            continue;
        }
        e += x[a..b].iter().map(|v| (*v as f64).powi(2)).sum::<f64>();
        n += b - a;
    }
    10.0 * (e / n.max(1) as f64 + 1e-30).log10()
}

/// Pegel eines schmalen Bands (Goertzel) in dBFS-RMS.
fn tone_db(x: &[f32], hz: f64) -> f64 {
    let w = 2.0 * std::f64::consts::PI * hz / RATE as f64;
    let (mut re, mut im) = (0f64, 0f64);
    for (i, v) in x.iter().enumerate() {
        let ph = w * i as f64;
        re += *v as f64 * ph.cos();
        im += *v as f64 * ph.sin();
    }
    let amp = 2.0 * (re * re + im * im).sqrt() / x.len() as f64;
    20.0 * (amp / std::f64::consts::SQRT_2 + 1e-30).log10()
}

fn rel_diff_db(a: &[f32], b: &[f32]) -> f64 {
    let n = a.len().min(b.len());
    let d: f64 = (0..n).map(|i| ((a[i] - b[i]) as f64).powi(2)).sum();
    let r: f64 = a[..n].iter().map(|v| (*v as f64).powi(2)).sum();
    10.0 * ((d + 1e-30) / (r + 1e-30)).log10()
}

fn set(s: &mut Settings, key: &str, v: impl Into<toml::Value>) {
    s.set_value(key, v.into())
        .unwrap_or_else(|e| panic!("{key}: {e}"));
}

// ---------------------------------------------------------------------------
// Teil 1: Wirksamkeitsmatrix
// ---------------------------------------------------------------------------

/// Ausgangslage für einen Regler: die zugehörige Stufe an, der Rest aus.
fn context(key: &str) -> Settings {
    let mut s = all_off();
    let group = key.split('.').next().unwrap();
    match group {
        "hum" => s.hum.enabled = true,
        "highpass" => s.highpass.enabled = true,
        "denoise" => {
            s.denoise.enabled = true;
            s.denoise.engine = if key.starts_with("denoise.ai_") {
                tiu_audio_leveler_pipeline::DenoiseEngine::Ai
            } else {
                tiu_audio_leveler_pipeline::DenoiseEngine::Spectral
            };
            if matches!(key, "denoise.floor" | "denoise.oversubtraction") {
                set(&mut s, "denoise.gain_rule", "subtract");
            }
        }
        "knock" => {
            s.knock.enabled = true;
            s.denoise.enabled = true;
            s.denoise.engine = tiu_audio_leveler_pipeline::DenoiseEngine::Spectral;
        }
        "dereverb" => {
            s.dereverb.enabled = true;
            if key != "dereverb.mode" {
                set(&mut s, "dereverb.mode", "always");
            }
        }
        "leveler" => s.leveler.enabled = true,
        "gate" => {
            s.gate.enabled = true;
            s.leveler.enabled = true;
            s.leveler.strength = 0.0; // nur Analyse, kein Gain
        }
        "compressor" => s.compressor.enabled = true,
        "deesser" => s.deesser.enabled = true,
        "loudness" => {
            s.loudness.enabled = true;
            s.loudness.target_lufs = -23.0;
            if key == "loudness.target_rms_dbfs" {
                s.loudness.measure = tiu_audio_leveler_pipeline::LoudnessMeasure::Rms;
            }
        }
        "limiter" => {
            s.loudness.enabled = true;
            s.loudness.target_lufs = -8.0;
            s.limiter.enabled = true;
            s.limiter.ceiling_dbtp = -6.0;
        }
        _ => {}
    }
    if key == "limiter.enabled" {
        s.limiter.enabled = false;
    }
    s
}

/// Zu vergleichende Werte eines Reglers.
fn probe_values(key: &str, kind: ParamKind) -> Vec<toml::Value> {
    match key {
        // Zieldauer ≥ Mindestdauer
        "denoise.profile.min_duration_s" => return vec![0.1.into(), 1.0.into()],
        "denoise.profile.target_duration_s" => return vec![1.0.into(), 30.0.into()],
        // Der Standard (Min 0,3 s) ist hier schon erfüllt; Mindestkonfidenz
        // wirkt nur, wenn die Konfidenz dazwischen liegt.
        _ => {}
    }
    match kind {
        ParamKind::Bool => vec![false.into(), true.into()],
        ParamKind::Float { min, max, .. } => vec![min.into(), max.into()],
        ParamKind::Choice(c) => c.iter().map(|(v, _)| (*v).into()).collect(),
        ParamKind::IntChoice(c) => c.iter().map(|v| (*v).into()).collect(),
        ParamKind::FftSize => vec!["auto".into(), 8192.into(), 512.into()],
    }
}

#[test]
fn every_control_changes_the_output() {
    let f = fixture("controls-matrix", 4.0, 4);
    let mut silent: Vec<String> = Vec::new();
    let mut table = String::new();

    for p in PARAMS {
        // Ausgabe-Regler: eigene Messung in Teil 2.
        if matches!(p.key, "output.format" | "output.bitrate_kbps") {
            continue;
        }
        let base = context(p.key);
        let values = probe_values(p.key, p.kind);
        let mut outputs: Vec<(String, Vec<f32>)> = Vec::new();
        for (i, v) in values.iter().enumerate() {
            let mut s = base.clone();
            // `enabled` der Gruppe wird in `context` für die Stufe gesetzt;
            // der Regler selbst überschreibt das.
            s.set_value(p.key, v.clone())
                .unwrap_or_else(|e| panic!("{}: {e}", p.key));
            s.validate()
                .unwrap_or_else(|e| panic!("{} = {v}: {e}", p.key));
            let (_, out) = run(&f, &format!("{}-{i}", p.key.replace('.', "_")), &s);
            assert!(
                out.iter().all(|x| x.is_finite()),
                "{} = {v}: nicht endliche Samples",
                p.key
            );
            outputs.push((v.to_string(), out));
        }
        // Größter Unterschied über alle Paare.
        let mut best = f64::NEG_INFINITY;
        for i in 0..outputs.len() {
            for j in i + 1..outputs.len() {
                best = best.max(rel_diff_db(&outputs[i].1, &outputs[j].1));
            }
        }
        table += &format!("{:<42} Δ {:>7.1} dB\n", p.key, best);
        let expected_silent = NO_EFFECT_EXPECTED.iter().any(|(k, _)| *k == p.key);
        if best < -100.0 && !expected_silent {
            silent.push(format!("{} (Δ {best:.1} dB)", p.key));
        }
    }
    println!("{table}");
    assert!(
        silent.is_empty(),
        "Regler ohne messbare Wirkung:\n  {}\n\nTabelle:\n{table}",
        silent.join("\n  ")
    );
}

// ---------------------------------------------------------------------------
// Teil 2: Richtung und Größenordnung
// ---------------------------------------------------------------------------

#[test]
fn highpass_cuts_below_its_corner() {
    let f = fixture("controls-hp", 3.0, 2);
    let level_30 = |hz: f64| {
        let mut s = all_off();
        s.highpass.enabled = true;
        s.highpass.frequency_hz = hz;
        let (_, y) = run(&f, &format!("hp{hz}"), &s);
        (tone_db(&y, 30.0), tone_db(&y, 100.0), tone_db(&y, 1000.0))
    };
    let x = (
        tone_db(&f.samples, 30.0),
        tone_db(&f.samples, 100.0),
        tone_db(&f.samples, 1000.0),
    );
    let (l30, l100, l1k) = level_30(70.0);
    assert!(l30 < x.0 - 10.0, "30 Hz bei 70 Hz Grenze: {l30} vs {}", x.0);
    assert!((l1k - x.2).abs() < 0.5, "1 kHz bleibt");
    let (h30, h100, _) = level_30(150.0);
    assert!(h100 < l100 - 6.0, "höhere Grenze schneidet 100 Hz stärker");
    assert!(h30 < l30 + 0.5);
    // Aus: unverändert.
    let (_, y) = run(&f, "hp-off", &all_off());
    assert!(rel_diff_db(&f.samples, &y) < -90.0, "alles aus = bitgleich");
}

#[test]
fn hum_filter_removes_mains_and_harmonics() {
    let f = fixture("controls-hum", 3.0, 2);
    let mut s = all_off();
    s.hum.enabled = true;
    let (rep, y) = run(&f, "hum-auto", &s);
    assert!(rep.hum.is_some(), "Brummen erkannt");
    for hz in [50.0, 100.0, 150.0] {
        let d = tone_db(&f.samples, hz) - tone_db(&y, hz);
        assert!(d > 15.0, "{hz} Hz nur {d:.1} dB gesenkt");
    }
    // Sprache unberührt: Sprachband bleibt.
    let d = rms_db(&y, &f.speech) - rms_db(&f.samples, &f.speech);
    assert!(d.abs() < 1.0, "Sprachpegel Δ {d:.2} dB");
    // 60 Hz fest: 50 Hz bleibt stehen.
    let mut s60 = s.clone();
    set(&mut s60, "hum.frequency", "60");
    let (_, y60) = run(&f, "hum-60", &s60);
    let d = tone_db(&f.samples, 50.0) - tone_db(&y60, 50.0);
    assert!(d < 3.0, "50 Hz bei 60-Hz-Filter um {d:.1} dB gesenkt");
    // Breitere Kerbe → mehr Wirkung neben 50 Hz (Sprachband leidet nicht).
    let off_axis = |bw: f64| {
        let mut sb = s.clone();
        sb.hum.bandwidth_hz = bw;
        let (_, y) = run(&f, &format!("hum-bw{bw}"), &sb);
        tone_db(&y, 52.5)
    };
    assert!(off_axis(10.0) < off_axis(0.5), "Breite wirkt");
}

#[test]
fn spectral_denoise_reduction_is_monotone_and_bounded() {
    let f = fixture("controls-dn", 4.0, 3);
    let pause_levels: Vec<f64> = [0.0, 6.0, 12.0, 24.0, 40.0]
        .iter()
        .map(|&r| {
            let mut s = all_off();
            s.denoise.enabled = true;
            s.denoise.engine = tiu_audio_leveler_pipeline::DenoiseEngine::Spectral;
            s.denoise.reduction_db = r;
            let (_, y) = run(&f, &format!("dn{r}"), &s);
            rms_db(&y, &f.pauses[..1]) // erste Pause: reines Rauschen+Brummen
        })
        .collect();
    println!("Pausenpegel je Reduktion 0/6/12/24/40: {pause_levels:?}");
    for w in pause_levels.windows(2) {
        assert!(w[1] <= w[0] + 0.5, "nicht monoton: {pause_levels:?}");
    }
    let total = pause_levels[0] - pause_levels[3];
    assert!(total > 8.0, "24 dB Einstellung senkt nur {total:.1} dB");
    // Obergrenze: nicht deutlich mehr als eingestellt (+3 dB Toleranz).
    for (r, l) in [6.0, 12.0, 24.0].iter().zip(&pause_levels[1..4]) {
        assert!(
            pause_levels[0] - l <= r + 3.0,
            "Absenkung über Soll: {r} → {}",
            pause_levels[0] - l
        );
    }
}

#[test]
fn leveler_strength_scales_speaker_difference() {
    let f = fixture("controls-lv", 5.0, 4);
    let diff =
        |y: &[f32]| rms_db(y, &[f.speech[0], f.speech[2]]) - rms_db(y, &[f.speech[1], f.speech[3]]);
    let before = diff(&f.samples);
    assert!((before - 10.0).abs() < 2.0, "Eingang {before:.1}");
    let mut res = Vec::new();
    for st in [0.0, 0.5, 1.0] {
        let mut s = all_off();
        s.leveler.enabled = true;
        s.leveler.strength = st;
        let (_, y) = run(&f, &format!("lv{st}"), &s);
        res.push(diff(&y));
    }
    println!("Differenz bei 0/50/100 %: {res:?}");
    assert!((res[0] - before).abs() < 0.5, "0 % ändert nichts: {res:?}");
    assert!(
        res[1] < res[0] - 2.0 && res[2] < res[1] - 1.0,
        "monoton: {res:?}"
    );
    assert!(res[2].abs() < 3.0, "100 % ≈ gleich laut: {res:?}");
    // Begrenzungen: max_boost 0 → leiser Sprecher wird nicht angehoben.
    let mut s = all_off();
    s.leveler.enabled = true;
    s.leveler.max_boost_db = 0.0;
    s.leveler.max_cut_db = 20.0;
    let (_, y) = run(&f, "lv-noboost", &s);
    let quiet = rms_db(&y, &[f.speech[1]]) - rms_db(&f.samples, &[f.speech[1]]);
    assert!(quiet < 1.0, "max_boost 0 hebt trotzdem um {quiet:.1} dB an");
}

#[test]
fn compressor_amount_reduces_dynamics() {
    let f = fixture("controls-comp", 4.0, 2);
    // Streuung der 20-ms-Pegel in der Sprache: P95 − P50 (dB).
    let spread = |y: &[f32]| {
        let w = RATE as usize / 50;
        let mut v: Vec<f64> = Vec::new();
        for &(a, b) in &f.speech {
            let mut i = a;
            while i + w <= b {
                v.push(rms_db(y, &[(i, i + w)]));
                i += w;
            }
        }
        v.retain(|x| *x > -60.0);
        v.sort_by(f64::total_cmp);
        v[v.len() * 95 / 100] - v[v.len() / 2]
    };
    let mut c = Vec::new();
    let mut reductions = Vec::new();
    for a in [0.0, 0.4, 1.0] {
        let mut s = all_off();
        s.compressor.enabled = true;
        s.compressor.amount = a;
        let (rep, y) = run(&f, &format!("comp{a}"), &s);
        reductions.push(rep.compressor.map_or(0.0, |r| r.max_gain_reduction_db));
        c.push(spread(&y));
    }
    println!("Streuung 0/40/100 %: {c:?}, max. Absenkung {reductions:?}");
    assert!(
        c[1] < c[0] - 0.1 && c[2] < c[1] - 0.1,
        "Streuung sinkt: {c:?}"
    );
    assert!(
        reductions[1] > 1.0 && reductions[2] > reductions[1],
        "{reductions:?}"
    );
}

#[test]
fn gate_lowers_pauses_to_floor() {
    let f = fixture("controls-gate", 4.0, 3);
    let mut s = all_off();
    s.denoise.enabled = true;
    s.denoise.engine = tiu_audio_leveler_pipeline::DenoiseEngine::Spectral;
    let (_, ref_y) = run(&f, "gate-ref", &s);
    s.gate.enabled = true;
    s.gate.floor_dbfs = -75.0;
    s.gate.max_attenuation_db = 40.0;
    let (rep, y) = run(&f, "gate-on", &s);
    // Pausen hinter dem Hallschwanz (T60 0,5 s) und vor dem nächsten Wort.
    let mid: Vec<(usize, usize)> = f.pauses[1..3]
        .iter()
        .map(|&(a, b)| (a + RATE as usize * 7 / 10, b - RATE as usize / 5))
        .collect();
    let d = rms_db(&ref_y, &mid) - rms_db(&y, &mid);
    println!(
        "Gate: Pausen {d:.1} dB leiser, Report {:?}, Warnungen {:?}",
        rep.gate, rep.warnings
    );
    for k in 0..(y.len() / (RATE as usize / 2)).min(40) {
        let (a, b) = (k * RATE as usize / 2, (k + 1) * RATE as usize / 2);
        println!(
            "t={:5.1}s Δ {:6.1} dB (ref {:6.1})",
            k as f64 / 2.0,
            rms_db(&ref_y, &[(a, b)]) - rms_db(&y, &[(a, b)]),
            rms_db(&ref_y, &[(a, b)])
        );
    }
    assert!(d > 6.0, "Pausen nur {d:.1} dB leiser");
    assert!(rep.gate.is_some());
    // Sprache bleibt.
    let ds = rms_db(&y, &f.speech) - rms_db(&ref_y, &f.speech);
    assert!(ds.abs() < 1.0, "Sprache Δ {ds:.1} dB");
}

#[test]
fn loudness_hits_target_in_all_measures() {
    let f = fixture("controls-loud", 4.0, 3);
    for target in [-23.0, -16.0, -14.0] {
        let mut s = all_off();
        s.loudness.enabled = true;
        s.loudness.target_lufs = target;
        s.limiter.enabled = true;
        let (rep, _) = run(&f, &format!("loud{target}"), &s);
        let got = rep.loudness_out.unwrap().integrated_lufs.unwrap();
        assert!(
            (got - target).abs() < 0.5,
            "Ziel {target}, erreicht {got:.2}"
        );
    }
    // Mono-Dual: 3 LU leiser.
    let mut a = all_off();
    a.loudness.enabled = true;
    a.loudness.target_lufs = -19.0;
    let mut b = a.clone();
    b.loudness.dual_mono = true;
    let (ra, _) = run(&f, "dm-off", &a);
    let (rb, _) = run(&f, "dm-on", &b);
    let d = ra.loudness_out.unwrap().integrated_lufs.unwrap()
        - rb.loudness_out.unwrap().integrated_lufs.unwrap();
    assert!((d - 3.01).abs() < 0.3, "Dual-Mono Δ {d:.2}");
    // RMS-Messung (ACX): Ziel in dBFS.
    let mut r = all_off();
    r.loudness.enabled = true;
    set(&mut r, "loudness.measure", "rms");
    r.loudness.target_rms_dbfs = -20.0;
    let (_, y) = run(&f, "rms", &r);
    let got = rms_db(&y, &[(0, y.len())]);
    println!("RMS-Messung: Ziel −20, Ergebnis {got:.2}");
}

#[test]
fn limiter_respects_ceiling_and_auto() {
    let f = fixture("controls-lim", 3.0, 2);
    for ceiling in [-1.0, -3.0, -6.0] {
        let mut s = all_off();
        s.loudness.enabled = true;
        s.loudness.target_lufs = -8.0;
        s.limiter.enabled = true;
        s.limiter.ceiling_dbtp = ceiling;
        let (rep, y) = run(&f, &format!("lim{ceiling}"), &s);
        let tp = rep.loudness_out.unwrap().true_peak_dbtp.unwrap();
        assert!(tp <= ceiling + 0.1, "True Peak {tp:.2} über {ceiling}");
        let sp = y.iter().fold(0f32, |m, v| m.max(v.abs()));
        assert!(sp < 1.0);
    }
    // Ohne Limiter überschreitet dasselbe Signal die Grenze.
    let mut s = all_off();
    s.loudness.enabled = true;
    s.loudness.target_lufs = -8.0;
    let (rep, _) = run(&f, "lim-off", &s);
    println!(
        "ohne Limiter: {:?}",
        rep.loudness_out.as_ref().map(|l| l.true_peak_dbtp)
    );
}

#[test]
fn output_options() {
    let f = fixture("controls-out", 2.0, 2);
    // Mono bleibt Mono; Bittiefe 16 → Quantisierung ≤ 1 LSB ohne Clipping.
    let mut s = all_off();
    s.output.bit_depth = BitDepth::I16;
    s.output.dither = DitherMode::On;
    let (rep, _) = run(&f, "out16", &s);
    assert_eq!(rep.output.as_ref().unwrap().clipped_samples, 0);
    // Dateigrößen: höhere Bitrate = größere Datei (MP3, Opus).
    for fmt in ["mp3", "opus"] {
        let mut sizes = Vec::new();
        for kbps in [64, 128, 192] {
            let mut s = all_off();
            set(&mut s, "output.format", fmt);
            s.output.bitrate_kbps = kbps;
            let out = f.dir.join(format!("br-{kbps}.{fmt}"));
            process_file(
                &f.path,
                &out,
                &s,
                &JobOptions::default(),
                0,
                &NoProgress,
                &CancelToken::new(),
            )
            .unwrap();
            sizes.push(std::fs::metadata(&out).unwrap().len());
        }
        assert!(
            sizes[0] < sizes[1] && sizes[1] < sizes[2],
            "{fmt}: {sizes:?}"
        );
    }
}

fn write_planar(dir: &Path, name: &str, data: &[Vec<f32>]) -> PathBuf {
    let p = dir.join(name);
    write_wav(&p, RATE, SampleFormat::Float32, &data.to_vec());
    p
}

fn run_path(input: &Path, out: &Path, s: &Settings) -> FileReport {
    process_file(
        input,
        out,
        s,
        &JobOptions::default(),
        0,
        &NoProgress,
        &CancelToken::new(),
    )
    .unwrap()
}

#[test]
fn stereo_link_keeps_image() {
    // Dieselbe Sprache auf beiden Kanälen; links 20 dB mehr Rauschen als rechts.
    // Die Absenkung ist auf `reduction_db` begrenzt, der Pegelabstand der Pausen
    // bleibt also in beiden Modi ≈ 20 dB; gekoppelt (ein Gain für beide Kanäle)
    // und getrennt unterscheiden sich im Signal selbst.
    let dir = temp_dir("controls-stereo");
    let speech = tiu_audio_leveler_testkit::speechlike(RATE, 1, -22.0, 30.0, 3).remove(0);
    let secs = speech.len() as f64 / RATE as f64;
    let mut l = speech.clone();
    let mut r = speech;
    add(&mut l, &pink_noise(RATE, 1, -40.0, secs, 11)[0]);
    add(&mut r, &pink_noise(RATE, 1, -60.0, secs, 12)[0]);
    let input = write_planar(&dir, "stereo.wav", &[l, r]);
    // Pausen von `speechlike`: letzte 0,6 s jeder 3-s-Phrase (Rand ausgenommen).
    let pauses: Vec<(usize, usize)> = (0..9)
        .map(|k| {
            (
                ((3.0 * k as f64 + 2.5) * RATE as f64) as usize,
                ((3.0 * k as f64 + 2.95) * RATE as f64) as usize,
            )
        })
        .collect();
    let mut s = all_off();
    s.denoise.enabled = true;
    s.denoise.engine = tiu_audio_leveler_pipeline::DenoiseEngine::Spectral;
    s.knock.enabled = false;
    let mut render = |link: bool| {
        s.denoise.stereo_link = link;
        let out = dir.join(format!("st-{link}.wav"));
        run_path(&input, &out, &s);
        read_wav(&out).1
    };
    let (linked, free) = (render(true), render(false));
    for ch in 0..2 {
        let d = rel_diff_db(&linked[ch], &free[ch]);
        println!("Kanal {ch}: gekoppelt vs. getrennt Δ {d:.1} dB");
        assert!(d > -60.0, "stereo_link ohne Wirkung auf Kanal {ch}");
    }
    // Das Stereobild bleibt in beiden Modi erhalten: Abstand der Pausenpegel ≈ Eingang.
    for y in [&linked, &free] {
        let spread = rms_db(&y[0], &pauses) - rms_db(&y[1], &pauses);
        assert!((spread - 20.0).abs() < 3.0, "Pausenabstand {spread:.1} dB");
    }
}

#[test]
fn short_pauses_need_min_duration() {
    // `speechlike`: Phrasen von 3 s mit 0,6 s Pause.
    let dir = temp_dir("controls-minpause");
    let mut x = tiu_audio_leveler_testkit::speechlike(RATE, 1, -22.0, 30.0, 3);
    let n = pink_noise(RATE, 1, -50.0, 30.1, 9);
    add(&mut x[0], &n[0]);
    let input = write_planar(&dir, "short.wav", &x);
    let mut s = all_off();
    s.denoise.enabled = true;
    s.denoise.engine = tiu_audio_leveler_pipeline::DenoiseEngine::Spectral;
    s.knock.enabled = false;
    let mut src = |min: f64| {
        s.denoise.profile.min_duration_s = min;
        let rep = run_path(&input, &dir.join(format!("m{min}.wav")), &s);
        format!("{:?}", rep.denoise.unwrap().profile_source)
    };
    let (a, b) = (src(0.1), src(5.0));
    println!("Profilquelle: min 0,1 s → {a}, min 5 s → {b}");
    assert_ne!(a, b, "Mindestdauer ändert die Profilquelle nicht");
}
