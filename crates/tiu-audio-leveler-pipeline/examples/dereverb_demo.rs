//! Demo: Hall-Analyse und Dereverb an einer Datei (Prototyp, nicht in der Pipeline).
//!
//! `cargo run --release -p tiu-audio-leveler-pipeline --example dereverb_demo -- \
//!     EINGABE AUSGABEORDNER [--t60 S] [--drr DB] [--amount 0..2] [--strength PROZENT] [--reduction DB]`
//!
//! Schreibt `<name>_dereverb.wav` und `<name>_delta.wav` (das Entfernte) und gibt
//! Analyse und Zeitverlauf aus. `--t60` und `--amount` überschreiben den Detektor.

use std::path::{Path, PathBuf};
use tiu_audio_leveler_analysis::{ReverbAnalyzer, ReverbParams, TimelineParams};
use tiu_audio_leveler_dsp::{DereverbParams, SpectralDereverb, StftEngine, auto_fft_size};
use tiu_audio_leveler_io::{AudioSpec, SampleFormat, create_sink, open_source};

fn read_all(path: &Path) -> (AudioSpec, Vec<Vec<f32>>) {
    let mut src = open_source(path).expect("Datei öffnen");
    let spec = src.spec();
    let mut data = vec![Vec::new(); spec.channels as usize];
    let mut buf = vec![Vec::new(); spec.channels as usize];
    loop {
        let n = src.read(&mut buf, 65_536).expect("Lesen");
        if n == 0 {
            break;
        }
        for (d, b) in data.iter_mut().zip(&buf) {
            d.extend_from_slice(&b[..n]);
        }
    }
    (spec, data)
}

fn write_all(path: &Path, spec: AudioSpec, data: &[Vec<f32>]) {
    let mut sink = create_sink(path, spec).expect("Ausgabe anlegen");
    let frames = data[0].len();
    let mut pos = 0;
    let mut buf = vec![Vec::new(); data.len()];
    while pos < frames {
        let n = 65_536.min(frames - pos);
        for (b, d) in buf.iter_mut().zip(data) {
            b.clear();
            b.extend_from_slice(&d[pos..pos + n]);
        }
        sink.write(&buf, n).expect("Schreiben");
        pos += n;
    }
    sink.finalize().expect("Abschließen");
}

fn db(x: f64) -> f64 {
    10.0 * x.max(1e-20).log10()
}

fn rms_db(d: &[Vec<f32>]) -> f64 {
    let (mut s, mut n) = (0f64, 0usize);
    for c in d {
        for v in c {
            s += (*v as f64).powi(2);
        }
        n += c.len();
    }
    db(s / n.max(1) as f64)
}

fn peak_db(d: &[Vec<f32>]) -> f64 {
    let p = d
        .iter()
        .flat_map(|c| c.iter())
        .fold(0f32, |m, v| m.max(v.abs()));
    20.0 * (p as f64).max(1e-10).log10()
}

/// Verzögerung (Samples) von `y` gegenüber `x` per FFT-Kreuzkorrelation.
fn lag_of(x: &[f32], y: &[f32]) -> i64 {
    use realfft::RealFftPlanner;
    let n = (x.len() + y.len()).next_power_of_two();
    let mut pl = RealFftPlanner::<f32>::new();
    let fwd = pl.plan_fft_forward(n);
    let inv = pl.plan_fft_inverse(n);
    let mut a = vec![0f32; n];
    let mut b = vec![0f32; n];
    a[..x.len()].copy_from_slice(x);
    b[..y.len()].copy_from_slice(y);
    let mut fa = fwd.make_output_vec();
    let mut fb = fwd.make_output_vec();
    fwd.process(&mut a, &mut fa).expect("FFT");
    fwd.process(&mut b, &mut fb).expect("FFT");
    for (p, q) in fb.iter_mut().zip(&fa) {
        *p *= q.conj();
    }
    let mut c = vec![0f32; n];
    inv.process(&mut fb, &mut c).expect("FFT");
    let (mut best, mut bi) = (0f32, 0usize);
    for (i, v) in c.iter().enumerate() {
        if v.abs() > best {
            best = v.abs();
            bi = i;
        }
    }
    if bi < n / 2 {
        bi as i64
    } else {
        bi as i64 - n as i64
    }
}

/// SRR in dB von `t` gegenüber `r` nach bestem Gain; liefert (SRR, Gain in dB).
fn srr_fit(r: &[f32], t: &[f32]) -> (f64, f64) {
    let n = r.len().min(t.len());
    let (mut rt, mut tt, mut rr) = (0f64, 0f64, 0f64);
    for i in 0..n {
        rt += r[i] as f64 * t[i] as f64;
        tt += (t[i] as f64).powi(2);
        rr += (r[i] as f64).powi(2);
    }
    let g = rt / tt.max(1e-30);
    let d = rr - 2.0 * g * rt + g * g * tt;
    (db(rr / d.max(1e-30)), 20.0 * g.abs().max(1e-10).log10())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 2 {
        eprintln!(
            "Aufruf: dereverb_demo EINGABE AUSGABEORDNER [--t60 S] [--drr DB] [--amount 0..2] [--strength PROZENT] [--reduction DB]"
        );
        std::process::exit(2);
    }
    let input = PathBuf::from(&args[0]);
    let outdir = PathBuf::from(&args[1]);
    let opt = |name: &str| -> Option<f64> {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .and_then(|v| v.parse().ok())
    };
    let force_t60 = opt("--t60");
    let force_amount = opt("--amount");
    // Prozent der Voreinstellung, z. B. 130; multipliziert die Stärke des Detektors.
    let strength = opt("--strength").map_or(1.0, |v| v / 100.0);
    let reduction = opt("--reduction");

    let (spec, data) = read_all(&input);
    let rate = spec.sample_rate;
    let frames = data[0].len();
    let n = auto_fft_size(rate);
    println!(
        "{}: {} Hz, {} Kanäle, {:.1} s, Pegel {:.1} dBFS RMS, Spitze {:.1} dBFS",
        input.display(),
        rate,
        spec.channels,
        frames as f64 / rate as f64,
        rms_db(&data),
        peak_db(&data)
    );

    // Pass 1: Analyse
    let mut eng = StftEngine::new(data.len(), n, false);
    let hop_s = eng.hop() as f64 / rate as f64;
    let mut an = ReverbAnalyzer::new(rate, n, hop_s, ReverbParams::default());
    eng.process(&data, frames, &mut [], |f| an.push(f.spectra));
    let analysis = an.finish();
    let tp = TimelineParams::default();
    let mut t60s: Vec<f64> = analysis.segments.iter().map(|s| s.t60).collect();
    t60s.sort_by(|a, b| a.total_cmp(b));
    println!("Rauschboden (Sprachband): {:.1} dB", analysis.floor_db);
    println!("Abklingphasen: {}", t60s.len());
    if !t60s.is_empty() {
        let q = |f: f64| t60s[((t60s.len() - 1) as f64 * f) as usize];
        println!(
            "T60-Kandidaten: q10 {:.2}  q25 {:.2}  q50 {:.2}  q75 {:.2}  q90 {:.2} s",
            q(0.1),
            q(0.25),
            q(0.5),
            q(0.75),
            q(0.9)
        );
    }
    match analysis.global(&tp) {
        Some(e) => println!(
            "Gesamtschätzung: T60 {:.2} s, Konfidenz {:.2}, {} Phasen",
            e.t60, e.confidence, e.segments
        ),
        None => println!("Gesamtschätzung: keine (zu wenige Abklingphasen)"),
    }
    let tl = analysis.timeline(&tp);
    println!("Verlauf (alle 5 s): Zeit  T60  Stärke");
    let per = (5.0 / hop_s) as usize;
    let total = tl.t60.len() * tl.step_frames;
    for f in (0..total).step_by(per.max(1)) {
        println!(
            "  {:6.1} s  {:.2}  {:.2}",
            f as f64 * hop_s,
            tl.t60_at(f),
            tl.amount_at(f)
        );
    }

    // Pass 2: Dereverb
    let preset = args
        .iter()
        .position(|a| a == "--preset")
        .and_then(|i| args.get(i + 1))
        .map(String::as_str)
        .unwrap_or("medium");
    let mut p = match preset {
        "mild" => DereverbParams::mild(),
        "strong" => DereverbParams::strong(),
        _ => DereverbParams::medium(),
    };
    if let Some(d) = opt("--drr") {
        p.drr_db = d;
    }
    if let Some(r) = reduction {
        p.reduction_db = r;
    }
    if let Some(v) = opt("--over") {
        p.oversubtraction = v;
    }
    if let Some(v) = opt("--release") {
        p.release_ms = v;
    }
    if let Some(v) = opt("--dd") {
        p.dd_alpha = v;
    }
    if let Some(v) = opt("--delay") {
        p.late_delay_ms = v;
    }
    let mut eng = StftEngine::new(data.len(), n, true);
    let mut dr = SpectralDereverb::new(data.len(), eng.bins(), hop_s, p);
    let mut input_pad = data.clone();
    for c in input_pad.iter_mut() {
        c.extend(std::iter::repeat_n(0.0, n));
    }
    let mut out = vec![Vec::new(); data.len()];
    eng.process(&input_pad, frames + n, &mut out, |f| {
        let k = f.index as usize;
        dr.set_t60(force_t60.unwrap_or_else(|| tl.t60_at(k)).max(0.1), hop_s);
        dr.set_amount(force_amount.unwrap_or_else(|| tl.amount_at(k)) * strength);
        dr.process(f.spectra);
    });
    let out: Vec<Vec<f32>> = out.into_iter().map(|c| c[n..n + frames].to_vec()).collect();
    let delta: Vec<Vec<f32>> = data
        .iter()
        .zip(&out)
        .map(|(a, b)| a.iter().zip(b).map(|(x, y)| x - y).collect())
        .collect();
    println!(
        "Ausgabe: Pegel {:.1} dBFS ({:+.1} dB), Spitze {:.1} dBFS, entfernt {:.1} dBFS RMS",
        rms_db(&out),
        rms_db(&out) - rms_db(&data),
        peak_db(&out),
        rms_db(&delta)
    );

    if let Some(i) = args.iter().position(|a| a == "--ref") {
        let (_, rf) = read_all(Path::new(&args[i + 1]));
        let mono = |d: &[Vec<f32>]| -> Vec<f32> {
            (0..d[0].len())
                .map(|k| d.iter().map(|c| c[k]).sum::<f32>() / d.len() as f32)
                .collect()
        };
        let (r, a, b) = (mono(&rf), mono(&data), mono(&out));
        let lag = lag_of(&r, &a);
        let sh = lag.max(0) as usize;
        let len = r.len().saturating_sub(sh).min(a.len().saturating_sub(sh));
        let from = rate as usize; // erste Sekunde auslassen
        let rr = &r[from.min(len)..len];
        let (s_in, g_in) = srr_fit(rr, &a[sh + from.min(len)..sh + len]);
        let (s_out, g_out) = srr_fit(rr, &b[sh + from.min(len)..sh + len]);
        // Hallfahne in Pausen: Leistung in Frames, in denen die Referenz sehr leise
        // ist, relativ zur Leistung in lauten Frames desselben Signals.
        {
            let blk = 1024usize;
            let nb = len / blk;
            let pw = |x: &[f32], b: usize| -> f64 {
                x[b * blk..(b + 1) * blk]
                    .iter()
                    .map(|v| (*v as f64).powi(2))
                    .sum::<f64>()
                    / blk as f64
            };
            let rp: Vec<f64> = (0..nb).map(|b| pw(&r, b)).collect();
            let mut sorted = rp.clone();
            sorted.sort_by(|a, b| a.total_cmp(b));
            let p95 = sorted[(nb as f64 * 0.95) as usize];
            let quiet: Vec<usize> = (0..nb)
                .filter(|&b| rp[b] < p95 * 10f64.powf(-2.5))
                .collect();
            let loud: Vec<usize> = (0..nb)
                .filter(|&b| rp[b] > p95 * 10f64.powf(-1.0))
                .collect();
            let ratio = |x: &[f32], off: usize| -> f64 {
                let m = |idx: &[usize]| {
                    idx.iter().map(|&b| pw(&x[off..], b)).sum::<f64>() / idx.len().max(1) as f64
                };
                db(m(&quiet) / m(&loud))
            };
            println!(
                "Pausen/laut (Referenz-Frames: {} leise, {} laut): Referenz {:+.1} dB, Eingang {:+.1} dB, Ausgang {:+.1} dB",
                quiet.len(),
                loud.len(),
                ratio(&r, 0),
                ratio(&a, sh),
                ratio(&b, sh)
            );
        }
        println!("Referenz: Verzögerung {lag} Samples");
        println!("  Eingang  gegen Referenz: SRR {s_in:+.1} dB (Gain {g_in:+.1} dB)");
        println!("  Ausgang  gegen Referenz: SRR {s_out:+.1} dB (Gain {g_out:+.1} dB)");
    }

    std::fs::create_dir_all(&outdir).expect("Ausgabeordner");
    let stem = input.file_stem().and_then(|s| s.to_str()).unwrap_or("out");
    let fmt = SampleFormat::Int24;
    let ospec = AudioSpec {
        format: fmt,
        ..spec
    };
    let pct = if (strength - 1.0).abs() > 1e-9 {
        format!("_{:.0}", strength * 100.0)
    } else {
        String::new()
    };
    let forced = if force_t60.is_some() || force_amount.is_some() {
        "_forced"
    } else {
        ""
    };
    let tag = format!("_{preset}{pct}{forced}");
    write_all(
        &outdir.join(format!("{stem}_dereverb{tag}.wav")),
        ospec,
        &out,
    );
    write_all(
        &outdir.join(format!("{stem}_delta{tag}.wav")),
        ospec,
        &delta,
    );
    println!("Geschrieben nach {}", outdir.display());
}
