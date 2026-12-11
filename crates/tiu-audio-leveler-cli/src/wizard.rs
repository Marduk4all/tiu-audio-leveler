//! `preset wizard`: Fragen stellen (am Terminal) oder aus Argumenten lesen,
//! Vorschlag samt Begründung ausgeben, auf Wunsch als Preset-Datei speichern.

use crate::args::WizardArgs;
use anyhow::{Context, Result};
use std::io::{BufRead, IsTerminal, Write};
use tiu_audio_leveler_cli::summary::annotate_preset;
use tiu_audio_leveler_pipeline::wizard::{Answers, QUESTIONS, Question, recommend};

fn given(a: &WizardArgs, id: &str) -> Option<String> {
    match id {
        "material" => a.material.clone(),
        "place" => a.place.clone(),
        "levels" => a.levels.clone(),
        "problems" => a.problems.clone(),
        "style" => a.style.clone(),
        "target" => a.target.clone(),
        "channels" => a.channels.clone(),
        _ => None,
    }
}

/// Eine Frage am Terminal stellen. Enter = Standard; Mehrfachauswahl: Nummern
/// durch Komma, `0` oder leer = keine.
fn ask(q: &Question, default: &str, input: &mut impl BufRead) -> Result<String> {
    println!("\n{}", q.title.de);
    for (i, c) in q.choices.iter().enumerate() {
        println!("  {}) {} – {}", i + 1, c.label.de, c.help.de);
    }
    let def_ids: Vec<&str> = default.split(',').filter(|s| !s.is_empty()).collect();
    let def_nums: Vec<String> = q
        .choices
        .iter()
        .enumerate()
        .filter(|(_, c)| def_ids.contains(&c.id))
        .map(|(i, _)| (i + 1).to_string())
        .collect();
    loop {
        if q.multi {
            print!("Nummern durch Komma, Enter = keine");
        } else {
            print!("Nummer, Enter = {}", def_nums.join(","));
        }
        print!(": ");
        std::io::stdout().flush().ok();
        let mut line = String::new();
        if input.read_line(&mut line)? == 0 {
            return Ok(default.to_string());
        }
        let line = line.trim();
        if line.is_empty() || line == "0" {
            return Ok(default.to_string());
        }
        let picked: Option<Vec<&str>> = line
            .split(',')
            .map(|n| {
                n.trim()
                    .parse::<usize>()
                    .ok()
                    .and_then(|n| q.choices.get(n.checked_sub(1)?))
                    .map(|c| c.id)
            })
            .collect();
        match picked {
            Some(p) if q.multi || p.len() == 1 => return Ok(p.join(",")),
            _ => println!("Bitte eine gültige Nummer eingeben."),
        }
    }
}

pub fn run(a: &WizardArgs) -> Result<()> {
    let interactive = !a.no_ask && std::io::stdin().is_terminal();
    let defaults = Answers::default();
    let mut pairs: Vec<(String, String)> = Vec::new();
    let stdin = std::io::stdin();
    let mut input = stdin.lock();
    if interactive {
        println!("Preset-Assistent – Fragen zur Aufnahme (Enter übernimmt den Standard).");
    }
    for q in &QUESTIONS {
        let value = match given(a, q.id) {
            Some(v) => v,
            None if interactive => {
                let def = match q.id {
                    "material" => defaults.material.to_string(),
                    "place" => defaults.place.to_string(),
                    "levels" => defaults.levels.to_string(),
                    "problems" => String::new(),
                    "style" => defaults.style.to_string(),
                    "target" => defaults.target.to_string(),
                    _ => defaults.channels.to_string(),
                };
                ask(q, &def, &mut input)?
            }
            None => continue,
        };
        pairs.push((q.id.to_string(), value));
    }
    let refs: Vec<(&str, &str)> = pairs
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    let answers = Answers::from_pairs(&refs).map_err(anyhow::Error::msg)?;
    let r = recommend(&answers);

    println!("\nVorschlag: Basis-Preset „{}“", r.base);
    if r.changes.is_empty() {
        println!("  keine Änderungen nötig");
    }
    for c in &r.changes {
        println!("  {:<34} = {:<10} {}", c.key, c.value, c.why.de);
    }
    for n in &r.notes {
        println!("\nHinweis: {}", n.de);
    }
    if let Some(path) = &a.save {
        let label = path
            .file_stem()
            .map_or("assistent".into(), |s| s.to_string_lossy().into_owned());
        std::fs::write(path, annotate_preset(&r.settings.to_preset_toml(&label)))
            .with_context(|| path.display().to_string())?;
        println!(
            "\nGespeichert: {}\nVerwenden mit: --preset {}",
            path.display(),
            path.display()
        );
    } else {
        println!(
            "\nSpeichern mit `--save mein.toml`, dann `--preset mein.toml`; \
             oder gleich das Basis-Preset `--preset {}` nehmen und mit --set anpassen.",
            r.base
        );
    }
    Ok(())
}
