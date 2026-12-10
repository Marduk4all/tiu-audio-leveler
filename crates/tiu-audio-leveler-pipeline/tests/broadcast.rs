//! A6: BWF `bext`, iXML und Cue-Marker bleiben in WAV-Ausgaben erhalten.

use std::path::{Path, PathBuf};
use tiu_audio_leveler_io::{BroadcastChunks, SampleFormat};
use tiu_audio_leveler_pipeline::{
    CancelToken, FileReport, JobOptions, NoProgress, OutputFormat, Settings, process_file,
};
use tiu_audio_leveler_testkit::{speechlike, temp_dir, write_wav};

const RATE: u32 = 48_000;
const IXML: &[u8] = b"<BWFXML><PROJECT>Folge 7</PROJECT><TRACK_LIST><TRACK_COUNT>1</TRACK_COUNT></TRACK_LIST></BWFXML>";

fn chunk(tag: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut v = tag.to_vec();
    v.extend_from_slice(&(data.len() as u32).to_le_bytes());
    v.extend_from_slice(data);
    if data.len() % 2 == 1 {
        v.push(0);
    }
    v
}

fn bext() -> Vec<u8> {
    let mut b = vec![0u8; 602 + 22];
    b[..9].copy_from_slice(b"Interview");
    b[256..261].copy_from_slice(b"Recor");
    b[338..346].copy_from_slice(&86_400_000u64.to_le_bytes()); // Zeitreferenz
    b[346..348].copy_from_slice(&1u16.to_le_bytes()); // Version 1
    b[602..].copy_from_slice(b"A=PCM,F=48000,W=16\r\n\0\0");
    b
}

fn cue() -> Vec<u8> {
    let mut c = 1u32.to_le_bytes().to_vec();
    c.extend_from_slice(&1u32.to_le_bytes());
    c.extend_from_slice(&48_000u32.to_le_bytes());
    c.extend_from_slice(b"data");
    c.extend_from_slice(&[0u8; 8]);
    c.extend_from_slice(&48_000u32.to_le_bytes());
    c
}

fn adtl() -> Vec<u8> {
    let mut l = b"adtl".to_vec();
    let mut labl = 1u32.to_le_bytes().to_vec();
    labl.extend_from_slice(b"Kapitel 1\0");
    l.extend_from_slice(&chunk(b"labl", &labl));
    l
}

/// WAV mit Broadcast-Chunks hinter den Audiodaten (wie viele Recorder).
fn broadcast_wav(dir: &Path, name: &str, channels: usize) -> PathBuf {
    let path = dir.join(name);
    write_wav(
        &path,
        RATE,
        SampleFormat::Int16,
        &speechlike(RATE, channels, -24.0, 8.0, 3),
    );
    let mut bytes = std::fs::read(&path).unwrap();
    for c in [
        chunk(b"bext", &bext()),
        chunk(b"iXML", IXML),
        chunk(b"cue ", &cue()),
        chunk(b"LIST", &adtl()),
    ] {
        bytes.extend_from_slice(&c);
    }
    let riff = (bytes.len() - 8) as u32;
    bytes[4..8].copy_from_slice(&riff.to_le_bytes());
    std::fs::write(&path, bytes).unwrap();
    path
}

fn run(input: &Path, output: &Path, s: &Settings, opts: &JobOptions) -> FileReport {
    process_file(input, output, s, opts, 0, &NoProgress, &CancelToken::new()).unwrap()
}

fn assert_preserved(output: &Path) {
    let c = BroadcastChunks::read(output);
    assert_eq!(c.names(), ["bext", "iXML", "cue", "LIST/adtl"]);
    assert_eq!(c.get(b"iXML").unwrap(), IXML);
    assert_eq!(c.get(b"cue ").unwrap(), cue());
    assert_eq!(c.get(b"LIST").unwrap(), adtl());
    assert_eq!(c.cue_points(), 1);
    // Zeitreferenz und Beschreibung unverändert.
    let b = c.get(b"bext").unwrap();
    assert_eq!(&b[..9], b"Interview");
    assert_eq!(
        u64::from_le_bytes(b[338..346].try_into().unwrap()),
        86_400_000
    );
}

#[test]
fn chunks_are_kept_and_bext_loudness_is_updated() {
    let dir = temp_dir("a6-keep");
    let input = broadcast_wav(&dir, "in.wav", 1);
    let output = dir.join("out.wav");
    let r = run(&input, &output, &spectral(), &JobOptions::default());
    assert_preserved(&output);
    let rep = r.broadcast.expect("Bericht");
    assert_eq!(rep.chunks, ["bext", "iXML", "cue", "LIST/adtl"]);
    assert_eq!(rep.cue_points, 1);
    assert!(rep.bext_loudness_updated);

    let b = BroadcastChunks::read(&output);
    let b = b.get(b"bext").unwrap();
    assert_eq!(u16::from_le_bytes([b[346], b[347]]), 2);
    let lufs = i16::from_le_bytes([b[412], b[413]]) as f64 / 100.0;
    let measured = r.loudness_out.unwrap().integrated_lufs.unwrap();
    assert!((lufs - measured).abs() < 0.01, "{lufs} {measured}");
    // Coding History bleibt erhalten.
    assert_eq!(&b[602..], b"A=PCM,F=48000,W=16\r\n\0\0");

    // Länge unverändert, Audio gültig.
    let (_, y) = tiu_audio_leveler_testkit::read_wav(&output);
    let (_, x) = tiu_audio_leveler_testkit::read_wav(&input);
    assert_eq!(y[0].len(), x[0].len());
}

#[test]
fn chunks_survive_tags_and_are_dropped_on_request_or_other_formats() {
    let dir = temp_dir("a6-opts");
    let input = broadcast_wav(&dir, "in.wav", 1);

    // Mit Metadaten (Tags werden nachträglich in die Datei geschrieben).
    let mut opts = JobOptions::default();
    opts.metadata.set("title", "Folge 7").unwrap();
    let out = dir.join("tagged.wav");
    run(&input, &out, &spectral(), &opts);
    assert_preserved(&out);

    // --no-metadata: nichts wird übernommen.
    let out = dir.join("plain.wav");
    let r = run(
        &input,
        &out,
        &spectral(),
        &JobOptions {
            drop_input_metadata: true,
            ..JobOptions::default()
        },
    );
    assert!(BroadcastChunks::read(&out).is_empty());
    assert!(r.broadcast.is_none());

    // FLAC kennt diese Chunks nicht.
    let mut s = spectral();
    s.output.format = OutputFormat::Flac;
    let r = run(&input, &dir.join("o.flac"), &s, &JobOptions::default());
    assert!(r.broadcast.is_none());
}

#[test]
fn ixml_is_dropped_when_the_channel_count_changes() {
    let dir = temp_dir("a6-mono");
    let input = broadcast_wav(&dir, "st.wav", 2);
    let mut s = spectral();
    s.output.mono = true;
    let out = dir.join("mono.wav");
    let r = run(&input, &out, &s, &JobOptions::default());
    let c = BroadcastChunks::read(&out);
    assert_eq!(c.names(), ["bext", "cue", "LIST/adtl"]);
    assert!(
        r.warnings.iter().any(|w| w.contains("iXML")),
        "{:?}",
        r.warnings
    );
}

#[test]
fn input_without_chunks_is_unchanged() {
    let dir = temp_dir("a6-none");
    let input = dir.join("plain.wav");
    write_wav(
        &input,
        RATE,
        SampleFormat::Int16,
        &speechlike(RATE, 1, -24.0, 4.0, 1),
    );
    let out = dir.join("out.wav");
    let r = run(&input, &out, &spectral(), &JobOptions::default());
    assert!(r.broadcast.is_none());
    assert!(BroadcastChunks::read(&out).is_empty());
}

/// Die Testsignale sind künstlich; die KI würde sie als Rauschen entfernen.
fn spectral() -> tiu_audio_leveler_pipeline::Settings {
    let mut s = tiu_audio_leveler_pipeline::Settings::default();
    s.denoise.engine = tiu_audio_leveler_pipeline::DenoiseEngine::Spectral;
    s
}
