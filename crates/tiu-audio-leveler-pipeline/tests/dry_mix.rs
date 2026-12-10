//! Dry/Wet-Mischung beim Export: Ergebnis und Original, wie die Vorschau sie spielt.

use std::path::Path;
use tiu_audio_leveler_io::SampleFormat;
use tiu_audio_leveler_pipeline::{
    BitDepth, CancelToken, DenoiseEngine, DitherMode, DryMix, FileReport, JobOptions, NoProgress,
    Settings, process_file,
};
use tiu_audio_leveler_testkit::{mix, read_wav, speechlike, temp_dir, white_noise, write_wav};

fn settings() -> Settings {
    let mut s = Settings::default();
    s.denoise.engine = DenoiseEngine::Spectral;
    s.output.bit_depth = BitDepth::F32;
    s.output.dither = DitherMode::Off;
    s
}

fn run(input: &Path, output: &Path, dry_mix: Option<DryMix>) -> FileReport {
    process_file(
        input,
        output,
        &settings(),
        &JobOptions {
            dry_mix,
            ..JobOptions::default()
        },
        0,
        &NoProgress,
        &CancelToken::new(),
    )
    .unwrap()
}

#[test]
fn export_equals_the_blend_heard_in_the_preview() {
    let dir = temp_dir("dry-mix");
    let data = mix(
        &speechlike(48_000, 2, -35.0, 6.0, 4),
        &white_noise(48_000, 2, -55.0, 6.0, 8),
        0.0,
    );
    let input = dir.join("in.wav");
    write_wav(&input, 48_000, SampleFormat::Float32, &data);

    let wet_path = dir.join("wet.wav");
    let wet_report = run(&input, &wet_path, None);
    let wet = read_wav(&wet_path).1;

    // Ohne Pegelausgleich: genau 0,3·Original + 0,7·Ergebnis.
    let p = dir.join("mix.wav");
    run(
        &input,
        &p,
        Some(DryMix {
            wet: 0.7,
            match_loudness: false,
        }),
    );
    let m = read_wav(&p).1;
    assert_eq!(m[0].len(), data[0].len());
    for c in 0..2 {
        for i in (0..m[c].len()).step_by(97) {
            let want = (0.3 * data[c][i] + 0.7 * wet[c][i]).clamp(-1.0, 1.0);
            assert!((m[c][i] - want).abs() < 1e-5, "Kanal {c}, Sample {i}");
        }
    }

    // Mit Pegelausgleich: das Original wird um (Lautheit Ergebnis − Eingang) verstärkt.
    let p2 = dir.join("mix2.wav");
    let r2 = run(
        &input,
        &p2,
        Some(DryMix {
            wet: 0.0,
            match_loudness: true,
        }),
    );
    let g = wet_report
        .loudness_out
        .as_ref()
        .unwrap()
        .integrated_lufs
        .unwrap()
        - wet_report.loudness_in.integrated_lufs.unwrap();
    let k = 10f32.powf(g as f32 / 20.0);
    let m2 = read_wav(&p2).1;
    for i in (0..m2[0].len()).step_by(101) {
        let want = (k * data[0][i]).clamp(-1.0, 1.0);
        assert!((m2[0][i] - want).abs() < 1e-4, "Sample {i}");
    }
    // Der Report misst die Mischung (hier: das angeglichene Original).
    let lufs = r2.loudness_out.unwrap().integrated_lufs.unwrap();
    let want = wet_report.loudness_out.unwrap().integrated_lufs.unwrap();
    assert!((lufs - want).abs() < 0.3, "{lufs} gegen {want}");
}
