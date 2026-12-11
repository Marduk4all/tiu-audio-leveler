//! Preset-Szenarien: Wie schlagen sich die eingebauten Presets auf typischem
//! Material? Synthetische Aufnahmen (kein echtes Material im Repo), jeweils mit
//! bekannten Sprach-/Pausenbereichen, damit Wirkung und Nebenwirkung messbar sind.
//!
//! Szenarien: Studio, Interview (zwei Sprecher, kleiner Raum), Outdoor (Rauschen
//! und Wind), hallender Raum, Konzert (Musik mit Publikum), Handy-Video (Abstands-
//! wechsel, Wind, Klicks), Brummen.
//!
//! Gemessen wird je Preset und Szenario:
//! * Lautheit und True Peak am Ausgang, Lautheitsumfang (LRA) vorher/nachher,
//! * SNR-Gewinn (Pausen gegen Sprache, ohne den Normalisierungsgain),
//! * Streuung der 400-ms-Sprachpegel (P90 − P10) vorher/nachher,
//! * größte Abweichung des Sprachspektrums (Oktavbänder, pegelbereinigt).
//!
//! `cargo test -p tiu-audio-leveler-pipeline --test preset_scenarios -- --nocapture`
//! druckt die Tabelle.

use realfft::RealFftPlanner;
use std::path::Path;
use tiu_audio_leveler_io::SampleFormat;
use tiu_audio_leveler_pipeline::{
    CancelToken, FileReport, JobOptions, NoProgress, Settings, process_file,
};
use tiu_audio_leveler_testkit::{
    Planar, Rng, convolve, db_to_amp, pink_noise, read_wav, synth_rir, synth_speech, temp_dir,
    write_wav,
};

const RATE: u32 = 48_000;
type Ranges = Vec<(usize, usize)>;

struct Scene {
    name: &'static str,
    data: Planar,
    /// Bereiche mit Nutzsignal (Sprache bzw. Musik).
    program: Ranges,
    /// Bereiche, in denen nur Störgeräusche liegen (kann leer sein).
    quiet: Ranges,
    music: bool,
}

fn secs(x: f64) -> usize {
    (x * RATE as f64) as usize
}

fn add(dst: &mut [f32], src: &[f32]) {
    for (d, s) in dst.iter_mut().zip(src) {
        *d += s;
    }
}

/// Sprecher nacheinander: `(f0, Pegel dBFS)`, je `turn_s` Sekunden, dazwischen `gap_s` Pause.
fn speakers(turns: &[(f64, f64)], turn_s: f64, gap_s: f64) -> (Vec<f32>, Ranges, Ranges) {
    let gap = secs(gap_s);
    let mut x = vec![0f32; gap];
    let mut program = Vec::new();
    let mut quiet = vec![(0, gap)];
    for (i, &(f0, level)) in turns.iter().enumerate() {
        let sp = synth_speech(RATE, turn_s, f0, level, 60 + i as u64);
        program.push((x.len(), x.len() + sp.samples.len()));
        x.extend_from_slice(&sp.samples);
        x.extend(std::iter::repeat_n(0.0, gap));
        quiet.push((x.len() - gap, x.len()));
    }
    (x, program, quiet)
}

/// Pausenbereiche hinter dem Hallschwanz und mit Abstand zur Sprache.
fn shrink(r: &Ranges, head_s: f64, tail_s: f64) -> Ranges {
    r.iter()
        .filter_map(|&(a, b)| {
            let (a, b) = (a + secs(head_s), b.saturating_sub(secs(tail_s)));
            (b > a + secs(0.2)).then_some((a, b))
        })
        .collect()
}

fn noisy(mut x: Vec<f32>, db: f64, seed: u64) -> Vec<f32> {
    let n = pink_noise(RATE, 1, db, x.len() as f64 / RATE as f64 + 0.1, seed);
    add(&mut x, &n[0]);
    x
}

fn hum(x: &mut [f32], db: f64) {
    let t = x.len() as f64 / RATE as f64;
    for (k, f) in [50.0f64, 100.0, 150.0, 200.0].iter().enumerate() {
        let a = db_to_amp(db - 4.0 * k as f64);
        for (i, v) in x.iter_mut().enumerate() {
            *v += (a * (2.0 * std::f64::consts::PI * f * i as f64 / RATE as f64).sin()) as f32;
        }
    }
    let _ = t;
}

fn scenes() -> Vec<Scene> {
    let mut v = Vec::new();

    // 1. Studio: ein Sprecher, trocken, sehr leises Rauschen.
    let (x, program, quiet) = speakers(&[(120.0, -20.0); 5], 4.0, 1.2);
    v.push(Scene {
        name: "studio",
        data: vec![noisy(x, -72.0, 1)],
        program,
        quiet: shrink(&quiet, 0.2, 0.2),
        music: false,
    });

    // 2. Interview: zwei Sprecher 12 dB auseinander, kleiner Raum (T60 0,35 s).
    let turns: Vec<(f64, f64)> = (0..6)
        .map(|i| {
            if i % 2 == 0 {
                (115.0, -19.0)
            } else {
                (205.0, -31.0)
            }
        })
        .collect();
    let (x, program, quiet) = speakers(&turns, 3.5, 1.2);
    let x = convolve(&x, &synth_rir(RATE, 0.35, 6.0, 3));
    v.push(Scene {
        name: "interview",
        data: vec![noisy(x, -58.0, 2)],
        program,
        quiet: shrink(&quiet, 0.5, 0.2),
        music: false,
    });

    // 3. Outdoor: Sprecher −24 dBFS, Rauschen −42 dBFS (SNR ≈ 18 dB), Wind unter 200 Hz.
    let (x, program, quiet) = speakers(&[(125.0, -24.0); 5], 4.0, 1.2);
    let mut x = noisy(x, -42.0, 4);
    let wind: Vec<f32> = {
        let w = pink_noise(RATE, 1, -22.0, x.len() as f64 / RATE as f64 + 0.1, 5);
        let mut lp = 0.0f32;
        w[0].iter()
            .enumerate()
            .map(|(i, s)| {
                lp += 0.02 * (s - lp); // grobe Tiefpass ≈ 150 Hz
                let gust = 0.6 + 0.4 * (i as f32 / RATE as f32 * 0.7).sin();
                lp * gust * 3.0
            })
            .collect()
    };
    add(&mut x, &wind);
    v.push(Scene {
        name: "outdoor",
        data: vec![x],
        program,
        quiet: shrink(&quiet, 0.2, 0.2),
        music: false,
    });

    // 4. Hallender Raum: T60 0,9 s, Direktschall schwach.
    let (x, program, quiet) = speakers(&[(118.0, -20.0); 5], 4.0, 1.6);
    let x = convolve(&x, &synth_rir(RATE, 0.9, -2.0, 8));
    v.push(Scene {
        name: "hall",
        data: vec![noisy(x, -60.0, 6)],
        program,
        quiet: shrink(&quiet, 1.0, 0.2),
        music: false,
    });

    // 5. Konzert: Akkordfolge mit Crescendo, Bass-Kick, Publikumsrauschen.
    v.push(concert());

    // 6. Handy-Video: Sprecher −32 dBFS, Abstand wechselt (Pegel ±9 dB), Wind, Klicks.
    let (mut x, program, quiet) = speakers(&[(130.0, -32.0); 6], 3.5, 1.0);
    for (i, &(a, b)) in program.iter().enumerate() {
        let g = db_to_amp([0.0, 9.0, -6.0, 9.0, 0.0, -9.0][i]) as f32;
        x[a..b].iter_mut().for_each(|s| *s *= g);
    }
    let mut x = noisy(x, -52.0, 9);
    let mut rng = Rng::new(77);
    for _ in 0..25 {
        // Klicks (Tastatur/Fingerkuppe): 3 ms Rauschbursts
        let at = ((rng.uniform() * 0.5 + 0.5) * (x.len() - 400) as f64) as usize;
        for i in 0..150 {
            x[at + i] += (rng.uniform() * 0.25 * (1.0 - i as f64 / 150.0)) as f32;
        }
    }
    v.push(Scene {
        name: "handy-video",
        data: vec![x],
        program,
        quiet: shrink(&quiet, 0.2, 0.2),
        music: false,
    });

    // 7. Brummen: Sprecher −22 dBFS, 50-Hz-Brummen −38 dBFS mit Harmonischen.
    let (x, program, quiet) = speakers(&[(115.0, -22.0); 5], 4.0, 1.2);
    let mut x = noisy(x, -62.0, 10);
    hum(&mut x, -38.0);
    v.push(Scene {
        name: "brummen",
        data: vec![x],
        program,
        quiet: shrink(&quiet, 0.2, 0.2),
        music: false,
    });
    v
}

fn concert() -> Scene {
    let total = 28.0;
    let n = secs(total);
    let chords: [[f64; 3]; 4] = [
        [220.0, 261.63, 329.63],
        [174.61, 220.0, 261.63],
        [261.63, 329.63, 392.0],
        [196.0, 246.94, 392.0],
    ];
    let mut x = vec![0f32; n];
    for (i, v) in x.iter_mut().enumerate() {
        let t = i as f64 / RATE as f64;
        let chord = &chords[((t / 7.0) as usize) % 4];
        let phase_t = t % 7.0;
        let env = (1.0 - (-phase_t * 6.0).exp()) * (-phase_t * 0.12).exp();
        // Crescendo −36 → −14 dBFS über das Stück
        let level = db_to_amp(-36.0 + 22.0 * t / total);
        let mut s = 0.0;
        for &f in chord {
            for k in 1..=7 {
                s += (2.0 * std::f64::consts::PI * f * k as f64 * t).sin() / k as f64;
            }
        }
        *v = (s * env * level * 0.18) as f32;
    }
    // Kick alle 0,5 s: 55 Hz mit schnellem Abfall
    let kick = (0.5 * RATE as f64) as usize;
    let mut at = 0;
    while at + 4000 < n {
        let lvl = db_to_amp(-30.0 + 18.0 * at as f64 / n as f64);
        for i in 0..4000 {
            let t = i as f64 / RATE as f64;
            x[at + i] +=
                (lvl * (-t * 28.0).exp() * (2.0 * std::f64::consts::PI * 55.0 * t).sin()) as f32;
        }
        at += kick;
    }
    let x = noisy(x, -44.0, 12);
    Scene {
        name: "konzert",
        data: vec![x],
        program: vec![(secs(1.0), n - secs(1.0))],
        quiet: vec![],
        music: true,
    }
}

// ---------------------------------------------------------------------------
// Messung
// ---------------------------------------------------------------------------

fn rms_db(x: &[f32], r: &Ranges) -> f64 {
    let (mut e, mut n) = (0f64, 0usize);
    for &(a, b) in r {
        let b = b.min(x.len());
        if a >= b {
            continue;
        }
        e += x[a..b].iter().map(|v| (*v as f64).powi(2)).sum::<f64>();
        n += b - a;
    }
    10.0 * (e / n.max(1) as f64 + 1e-30).log10()
}

/// P90 − P10 der 400-ms-Pegel im Programm (Pegel über −70 dBFS).
fn level_spread(x: &[f32], program: &Ranges) -> f64 {
    let w = secs(0.4);
    let mut v = Vec::new();
    for &(a, b) in program {
        let mut i = a;
        while i + w <= b.min(x.len()) {
            let l = rms_db(x, &vec![(i, i + w)]);
            if l > -70.0 {
                v.push(l);
            }
            i += w;
        }
    }
    v.sort_by(f64::total_cmp);
    if v.len() < 5 {
        return 0.0;
    }
    v[v.len() * 9 / 10] - v[v.len() / 10]
}

const BANDS: [(f64, f64); 7] = [
    (90.0, 180.0),
    (180.0, 355.0),
    (355.0, 710.0),
    (710.0, 1400.0),
    (1400.0, 2800.0),
    (2800.0, 5600.0),
    (5600.0, 11200.0),
];

/// Oktavband-Pegel (dB) über die Bereiche (gemittelte 4096er-Hann-Spektren).
fn band_levels(x: &[f32], r: &Ranges) -> [f64; 7] {
    const N: usize = 4096;
    let mut planner = RealFftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(N);
    let win: Vec<f32> = (0..N)
        .map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / N as f32).cos())
        .collect();
    let mut acc = [0f64; 7];
    let mut count = 0usize;
    for &(a, b) in r {
        let b = b.min(x.len());
        let mut i = a;
        while i + N <= b {
            let mut buf: Vec<f32> = x[i..i + N].iter().zip(&win).map(|(s, w)| s * w).collect();
            let mut spec = fft.make_output_vec();
            fft.process(&mut buf, &mut spec).unwrap();
            for (k, c) in spec.iter().enumerate() {
                let f = k as f64 * RATE as f64 / N as f64;
                for (bi, &(lo, hi)) in BANDS.iter().enumerate() {
                    if f >= lo && f < hi {
                        acc[bi] += c.norm_sqr() as f64;
                    }
                }
            }
            count += 1;
            i += N / 2;
        }
    }
    let mut out = [0f64; 7];
    for (o, a) in out.iter_mut().zip(acc) {
        *o = 10.0 * (a / count.max(1) as f64 + 1e-30).log10();
    }
    out
}

struct Row {
    scene: &'static str,
    preset: String,
    lufs: f64,
    tp: f64,
    lra_in: f64,
    lra_out: f64,
    snr_gain: Option<f64>,
    spread_in: f64,
    spread_out: f64,
    spec_dev: f64,
    /// Bandweise Abweichung (dB) des Spektrums, pegelbereinigt.
    #[allow(dead_code)]
    bands: [f64; 7],
    /// Hallfahne: Pegel 0,1–0,5 s nach Sprachende relativ zur Sprache (dB), ein/aus.
    tail_in: f64,
    tail_out: f64,
    hum_detected: bool,
    rt: f64,
}

fn run_preset(sc: &Scene, dir: &Path, name: &str, s: &Settings) -> (Row, Vec<f32>) {
    let input = dir.join(format!("{}.wav", sc.name));
    if !input.exists() {
        write_wav(&input, RATE, SampleFormat::Float32, &sc.data);
    }
    let out = dir.join(format!("{}-{name}.wav", sc.name));
    let mut s = s.clone();
    s.output.bit_depth = tiu_audio_leveler_pipeline::BitDepth::F32;
    s.output.dither = tiu_audio_leveler_pipeline::DitherMode::Off;
    let rep: FileReport = process_file(
        &input,
        &out,
        &s,
        &JobOptions::default(),
        0,
        &NoProgress,
        &CancelToken::new(),
    )
    .unwrap_or_else(|e| panic!("{} / {name}: {e}", sc.name));
    let y = read_wav(&out).1.remove(0);
    let x = &sc.data[0];
    let level_shift = rms_db(&y, &sc.program) - rms_db(x, &sc.program);
    let snr_gain = (!sc.quiet.is_empty()).then(|| {
        // SNR = Programm − Pausen; Gewinn = SNR_aus − SNR_ein
        (rms_db(&y, &sc.program) - rms_db(&y, &sc.quiet))
            - (rms_db(x, &sc.program) - rms_db(x, &sc.quiet))
    });
    let tails: Ranges = if sc.music {
        vec![]
    } else {
        sc.program
            .iter()
            .map(|&(_, b)| (b + secs(0.1), b + secs(0.5)))
            .collect()
    };
    let tail = |d: &[f32]| {
        if tails.is_empty() {
            f64::NAN
        } else {
            rms_db(d, &tails) - rms_db(d, &sc.program)
        }
    };
    let bi = band_levels(x, &sc.program);
    let bo = band_levels(&y, &sc.program);
    let mut bands = [0f64; 7];
    for i in 0..7 {
        bands[i] = (bo[i] - bi[i]) - level_shift;
    }
    // Ränder (90–180 Hz, > 5,6 kHz) sind Rauschen/Hochpass-dominiert; für die
    // Bewertung zählen 180 Hz … 5,6 kHz.
    let spec_dev = bands[1..6].iter().fold(0f64, |m, d| m.max(d.abs()));
    (
        Row {
            scene: sc.name,
            preset: name.to_string(),
            lufs: rep
                .loudness_out
                .as_ref()
                .and_then(|l| l.integrated_lufs)
                .unwrap_or(f64::NAN),
            tp: rep
                .loudness_out
                .as_ref()
                .and_then(|l| l.true_peak_dbtp)
                .unwrap_or(f64::NAN),
            lra_in: rep.loudness_in.lra_lu.unwrap_or(f64::NAN),
            lra_out: rep
                .loudness_out
                .as_ref()
                .and_then(|l| l.lra_lu)
                .unwrap_or(f64::NAN),
            snr_gain,
            spread_in: level_spread(x, &sc.program),
            spread_out: level_spread(&y, &sc.program),
            spec_dev,
            bands,
            tail_in: tail(x),
            tail_out: tail(&y),
            hum_detected: rep.hum.is_some(),
            rt: rep.realtime_factor,
        },
        y,
    )
}

fn print_table(rows: &[Row]) {
    println!(
        "{:<12} {:<22} {:>6} {:>6} {:>12} {:>9} {:>13} {:>8} {:>11} {:>5}",
        "Szene",
        "Preset",
        "LUFS",
        "TP",
        "LRA ein→aus",
        "SNR-Gew.",
        "Spreiz. ein→aus",
        "Spektr.",
        "Fahne e→a",
        "×RT"
    );
    for r in rows {
        println!(
            "{:<12} {:<22} {:>6.1} {:>6.1} {:>5.1}→{:<5.1} {:>9} {:>6.1}→{:<5.1} {:>7.1} {:>5.0}→{:<5.0} {:>5.0}",
            r.scene,
            r.preset,
            r.lufs,
            r.tp,
            r.lra_in,
            r.lra_out,
            r.snr_gain.map_or("–".into(), |v| format!("{v:+.1}")),
            r.spread_in,
            r.spread_out,
            r.spec_dev,
            r.tail_in,
            r.tail_out,
            r.rt
        );
    }
}

fn spectral(mut s: Settings) -> Settings {
    s.denoise.engine = tiu_audio_leveler_pipeline::DenoiseEngine::Spectral;
    s
}

/// Eingebaute Presets mit erzwungener spektraler Rauschreduktion: Die KI hält
/// die synthetische Sprache teils für Rauschen (siehe tests/denoise.rs); ihr
/// Klang gehört in einen Hörtest mit echten Aufnahmen.
fn presets_under_test() -> Vec<(String, Settings)> {
    [
        "podcast-stereo",
        "podcast-mono",
        "podcast-kraeftig",
        "ebu-r128",
        "raum-enthallt",
        "video-outdoor",
        "konzert-musik",
    ]
    .iter()
    .map(|n| (n.to_string(), spectral(Settings::preset(n).unwrap())))
    .collect()
}

fn find<'a>(rows: &'a [Row], scene: &str, preset: &str) -> &'a Row {
    rows.iter()
        .find(|r| r.scene == scene && r.preset == preset)
        .unwrap_or_else(|| panic!("{scene}/{preset}"))
}

#[test]
fn preset_matrix() {
    let dir = temp_dir("preset-scenarios");
    let mut rows = Vec::new();
    for sc in scenes() {
        for (name, s) in presets_under_test() {
            rows.push(run_preset(&sc, &dir, &name, &s).0);
        }
    }
    print_table(&rows);

    // Alle: Ziel-Lautheit erreicht, True Peak unter der Obergrenze.
    for r in &rows {
        let s = Settings::preset(&r.preset).unwrap();
        let target = s.loudness.target_lufs;
        assert!(
            (r.lufs - target).abs() < 1.0,
            "{} / {}: {:.1} LUFS statt {target}",
            r.scene,
            r.preset,
            r.lufs
        );
        assert!(
            r.tp <= s.limiter.ceiling_dbtp + 0.2,
            "{} / {}: TP {:.1}",
            r.scene,
            r.preset,
            r.tp
        );
    }
    // Studio: kaum Eingriff in Klang und Dynamik.
    let r = find(&rows, "studio", "podcast-stereo");
    assert!(r.spec_dev < 2.0, "Studio: Spektrum Δ {:.1} dB", r.spec_dev);
    assert!(
        r.lra_out > r.lra_in - 1.5,
        "Studio: LRA {}→{}",
        r.lra_in,
        r.lra_out
    );
    // Interview: Pegelunterschied der Sprecher wird deutlich verringert.
    let r = find(&rows, "interview", "podcast-stereo");
    assert!(
        r.lra_out < r.lra_in - 4.0,
        "Interview: LRA {}→{}",
        r.lra_in,
        r.lra_out
    );
    // Brummen: alle Sprach-Presets entfernen es (SNR-Gewinn > 25 dB).
    for p in [
        "podcast-stereo",
        "podcast-kraeftig",
        "ebu-r128",
        "video-outdoor",
    ] {
        let g = find(&rows, "brummen", p).snr_gain.unwrap();
        assert!(g > 25.0, "Brummen / {p}: SNR-Gewinn {g:.1} dB");
    }
    // Hall: raum-enthallt senkt die Hallfahne deutlich mehr als podcast-stereo.
    let (a, b) = (
        find(&rows, "hall", "raum-enthallt"),
        find(&rows, "hall", "podcast-stereo"),
    );
    assert!(
        a.tail_out < b.tail_out - 8.0,
        "Hallfahne {} vs {}",
        a.tail_out,
        b.tail_out
    );
    assert!(
        a.spec_dev < 5.0,
        "Enthallung verbiegt die Sprache: {:.1} dB",
        a.spec_dev
    );
    // Handy-Video: Abstandswechsel ausgeglichen, Sprache bleibt erkennbar.
    let r = find(&rows, "handy-video", "video-outdoor");
    assert!(
        r.lra_out < r.lra_in - 6.0,
        "Video: LRA {}→{}",
        r.lra_in,
        r.lra_out
    );
    assert!(r.spec_dev < 6.0, "Video: Spektrum Δ {:.1} dB", r.spec_dev);
    // Konzert: nur konzert-musik lässt Klang und Dynamik in Ruhe.
    let m = find(&rows, "konzert", "konzert-musik");
    assert!(m.spec_dev < 3.0, "Konzert: Spektrum Δ {:.1} dB", m.spec_dev);
    assert!(
        m.lra_out > m.lra_in - 3.0,
        "Konzert: LRA {}→{}",
        m.lra_in,
        m.lra_out
    );
    for p in ["podcast-stereo", "podcast-kraeftig", "video-outdoor"] {
        let o = find(&rows, "konzert", p);
        assert!(
            o.spec_dev > m.spec_dev + 4.0,
            "Konzert / {p}: Spektrum Δ {:.1} dB (konzert-musik {:.1}): Begründung für das eigene Preset",
            o.spec_dev,
            m.spec_dev
        );
    }
}

/// Basstöne (49 Hz = G1 mit Obertönen) sind kein Netzbrummen: das Preset
/// „konzert-musik“ lässt den Brummfilter ohnehin aus; hier zur Kontrolle, was
/// der Filter bei eingeschalteter „automatisch“-Erkennung täte.
#[test]
fn sustained_bass_is_reported_for_hum_check() {
    let dir = temp_dir("preset-bass");
    let n = secs(20.0);
    let x: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f64 / RATE as f64;
            let mut s = 0.0;
            for k in 1..=5 {
                s += (2.0 * std::f64::consts::PI * 49.0 * k as f64 * t).sin() / k as f64;
            }
            (0.12 * s) as f32
        })
        .collect();
    let sc = Scene {
        name: "bass",
        data: vec![noisy(x, -50.0, 21)],
        program: vec![(secs(1.0), n - secs(1.0))],
        quiet: vec![],
        music: true,
    };
    let mut s = spectral(Settings::preset("konzert-musik").unwrap());
    s.hum.enabled = true;
    let (row, _) = run_preset(&sc, &dir, "bass-hum-on", &s);
    println!(
        "Bass mit Brummfilter: Brummen erkannt: {}, Spektrum Δ {:.1} dB",
        row.hum_detected, row.spec_dev
    );
    // Begründung für `hum.enabled = false` in „konzert-musik“.
    assert!(
        row.hum_detected,
        "Brummfilter hält den Bass nicht mehr für Brummen"
    );
    let off = spectral(Settings::preset("konzert-musik").unwrap());
    let (row, _) = run_preset(&sc, &dir, "bass-hum-off", &off);
    assert!(
        !row.hum_detected && row.spec_dev < 2.0,
        "{:.1} dB",
        row.spec_dev
    );
}

/// Der Assistent liefert für typische Antworten Einstellungen, die auf dem
/// passenden Material tun, was die Antworten versprechen.
#[test]
fn wizard_recommendations_hold_up() {
    use tiu_audio_leveler_pipeline::wizard::{Answers, recommend};
    let dir = temp_dir("preset-wizard");
    let all = scenes();
    let scene = |n: &str| all.iter().find(|s| s.name == n).unwrap();

    // Konzert, Ziel Online-Video: Klang und Dynamik bleiben, Ziel −14 LUFS.
    let a = Answers::from_pairs(&[("material", "music"), ("target", "online-video")]).unwrap();
    let (row, _) = run_preset(
        scene("konzert"),
        &dir,
        "w-music",
        &spectral(recommend(&a).settings),
    );
    assert!((row.lufs + 14.0).abs() < 1.0, "{:.1} LUFS", row.lufs);
    assert!(
        row.spec_dev < 3.0 && row.lra_out > row.lra_in - 5.0,
        "{:.1} dB, LRA {}→{}",
        row.spec_dev,
        row.lra_in,
        row.lra_out
    );

    // Gespräch im halligen Raum: Hallfahne sinkt, Sprecher werden angeglichen.
    let a = Answers::from_pairs(&[
        ("material", "dialogue"),
        ("place", "hall"),
        ("levels", "varies"),
        ("problems", "reverb"),
    ])
    .unwrap();
    let s = spectral(recommend(&a).settings);
    let (hall, _) = run_preset(scene("hall"), &dir, "w-hall", &s);
    assert!(
        hall.tail_out < hall.tail_in - 10.0,
        "Fahne {}→{}",
        hall.tail_in,
        hall.tail_out
    );
    let (iv, _) = run_preset(scene("interview"), &dir, "w-interview", &s);
    assert!(
        iv.lra_out < iv.lra_in - 4.0,
        "Interview LRA {}→{}",
        iv.lra_in,
        iv.lra_out
    );

    // Hörbuch (ACX): RMS-Ziel −20 dBFS im Studio, Spitzen unter −3 dBTP.
    let a = Answers::from_pairs(&[("place", "studio"), ("target", "audiobook")]).unwrap();
    let s = spectral(recommend(&a).settings);
    let sc = scene("studio");
    let (row, y) = run_preset(sc, &dir, "w-acx", &s);
    let rms = rms_db(&y, &vec![(0, y.len())]);
    assert!(
        (-23.0..=-18.0).contains(&rms),
        "RMS {rms:.1} dBFS außerhalb ACX"
    );
    assert!(row.tp <= -3.0 + 0.2, "TP {:.1}", row.tp);
    let floor = rms_db(&y, &sc.quiet);
    assert!(floor <= -60.0, "Rauschteppich {floor:.1} dBFS über −60");
}
