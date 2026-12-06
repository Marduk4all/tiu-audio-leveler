//! Metadaten werden übernommen, ergänzt und lassen sich abschalten.

use std::path::Path;
use tiu_audio_leveler_pipeline::{
    CancelToken, JobOptions, Metadata, NoProgress, OutputFormat, Settings, process_file,
};

fn run(input: &Path, output: &Path, s: &Settings, opts: &JobOptions) -> Vec<String> {
    process_file(input, output, s, opts, 0, &NoProgress, &CancelToken::new())
        .unwrap()
        .warnings
}

#[test]
fn metadata_travels_through_formats() {
    let d = std::env::temp_dir().join(format!("tiu-meta-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let input = d.join("talk.wav");
    tiu_audio_leveler_testkit::write_wav(
        &input,
        44_100,
        tiu_audio_leveler_io::SampleFormat::Int16,
        &tiu_audio_leveler_testkit::speechlike(44_100, 1, -24.0, 6.0, 2),
    );
    let cover = d.join("cover.png");
    // Kopf eines PNG; der Inhalt wird nur durchgereicht.
    std::fs::write(&cover, b"\x89PNG\r\n\x1a\n0123456789").unwrap();
    let mut opts = JobOptions::default();
    opts.metadata.set("title", "Folge 3 – Über Töne").unwrap();
    opts.metadata.set("artist", "Testredaktion").unwrap();
    opts.metadata.set_cover(&cover).unwrap();
    assert!(opts.metadata.set("unsinn", "x").is_err());

    let mut previous = input.clone();
    let mut add = opts.clone();
    for (i, format) in [OutputFormat::Wav, OutputFormat::Flac, OutputFormat::Mp3]
        .into_iter()
        .enumerate()
    {
        let mut s = Settings::default();
        s.output.format = format;
        let output = d.join(format!("out{i}.{}", format.extension()));
        let warnings = run(&previous, &output, &s, &add);
        assert!(
            !warnings.iter().any(|w| w.contains("Metadaten")),
            "{warnings:?}"
        );
        let m = Metadata::read(&output);
        assert_eq!(m.get("title"), Some("Folge 3 – Über Töne"), "{format:?}");
        assert_eq!(m.get("artist"), Some("Testredaktion"), "{format:?}");
        assert!(m.has_cover(), "{format:?}");
        // Ab jetzt nur noch übernehmen.
        previous = output;
        add = JobOptions::default();
    }
    // Die Ausgabe mit Metadaten bleibt lesbar; abschalten entfernt sie.
    let clean = d.join("clean.wav");
    let off = JobOptions {
        drop_input_metadata: true,
        ..Default::default()
    };
    run(&previous, &clean, &Settings::default(), &off);
    assert!(Metadata::read(&clean).is_empty());
    std::fs::remove_dir_all(d).unwrap();
}
