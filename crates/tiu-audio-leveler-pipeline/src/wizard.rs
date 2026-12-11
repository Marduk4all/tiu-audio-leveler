//! Preset-Assistent: wenige Fragen zur Aufnahme, daraus ein Vorschlag.
//!
//! Die Logik ist unabhängig von der Oberfläche: [`QUESTIONS`] beschreibt die
//! Fragen (zweisprachig), [`Answers`] hält die Antworten, [`recommend`] macht
//! daraus Einstellungen samt Begründung je geänderten Wert. Ausgangspunkt ist
//! immer ein eingebautes Preset; der Assistent ändert nur, was die Antworten
//! verlangen, und nennt jede Änderung mit Grund.
//!
//! Regeln, die die Tests absichern: Musik bekommt nie Rauschreduktion, Leveler
//! oder Kompressor (verbiegen Klang und Dynamik); Hall und Zischlaute schalten
//! Enthallung bzw. De-Esser ein; Hörbuch (ACX) misst RMS und begrenzt auf −3 dBTP.

use crate::settings::{DereverbPreset, Settings};

/// Text in beiden Sprachen.
#[derive(Debug, Clone, Copy)]
pub struct Text {
    pub de: &'static str,
    pub en: &'static str,
}

const fn t(de: &'static str, en: &'static str) -> Text {
    Text { de, en }
}

/// Eine Antwortmöglichkeit.
#[derive(Debug, Clone, Copy)]
pub struct Choice {
    /// Kennung (CLI-Argument, stabil).
    pub id: &'static str,
    pub label: Text,
    pub help: Text,
}

const fn c(id: &'static str, label: Text, help: Text) -> Choice {
    Choice { id, label, help }
}

/// Eine Frage mit Einfach- oder Mehrfachauswahl.
#[derive(Debug, Clone, Copy)]
pub struct Question {
    pub id: &'static str,
    pub title: Text,
    pub multi: bool,
    pub choices: &'static [Choice],
}

pub const QUESTIONS: [Question; 7] = [
    Question {
        id: "material",
        title: t("Was nimmst du auf?", "What are you recording?"),
        multi: false,
        choices: &[
            c(
                "speech",
                t("Eine Stimme", "One voice"),
                t(
                    "Podcast, Hörbuch, Voiceover, Vortrag",
                    "Podcast, audiobook, voice-over, talk",
                ),
            ),
            c(
                "dialogue",
                t(
                    "Gespräch mit mehreren Sprechern",
                    "Conversation, several speakers",
                ),
                t(
                    "Interview, Runde; Sprecher unterschiedlich laut",
                    "Interview, panel; speakers at different levels",
                ),
            ),
            c(
                "video",
                t("Video / Handy-Aufnahme", "Video / phone recording"),
                t(
                    "Sprache mit wechselndem Abstand, Wind, Nebengeräuschen",
                    "Speech with changing distance, wind, background noise",
                ),
            ),
            c(
                "music",
                t(
                    "Musik / Konzert / Live-Mitschnitt",
                    "Music / concert / live recording",
                ),
                t(
                    "Kein Sprachmaterial: Klang und Dynamik bleiben unangetastet",
                    "Not speech: sound and dynamics stay untouched",
                ),
            ),
        ],
    },
    Question {
        id: "place",
        title: t("Wo wurde aufgenommen?", "Where was it recorded?"),
        multi: false,
        choices: &[
            c(
                "studio",
                t(
                    "Studio / ruhiger, trockener Raum",
                    "Studio / quiet, dry room",
                ),
                t("Kaum Rauschen, kaum Hall", "Little noise, little reverb"),
            ),
            c(
                "room",
                t("Wohnung / Büro", "Home / office"),
                t(
                    "Leichter Raumhall, etwas Rauschen",
                    "Some room reverb, some noise",
                ),
            ),
            c(
                "hall",
                t("Halliger Raum", "Reverberant space"),
                t(
                    "Kirche, Flur, kahler Raum: deutlicher Nachhall",
                    "Church, hallway, bare room: clear reverb",
                ),
            ),
            c(
                "outdoor",
                t("Draußen / laut", "Outdoors / noisy"),
                t("Wind, Verkehr, Menschen", "Wind, traffic, crowds"),
            ),
        ],
    },
    Question {
        id: "levels",
        title: t("Wie gleichmäßig ist der Pegel?", "How even is the level?"),
        multi: false,
        choices: &[
            c(
                "even",
                t("Gleichmäßig", "Even"),
                t(
                    "Feste Mikrofonposition, ein Sprecher",
                    "Fixed microphone position, one speaker",
                ),
            ),
            c(
                "varies",
                t("Schwankt", "Varies"),
                t(
                    "Sprecher oder Abstand wechseln spürbar",
                    "Speakers or distance change noticeably",
                ),
            ),
            c(
                "varies-a-lot",
                t("Schwankt stark", "Varies a lot"),
                t(
                    "Mal dicht am Mikrofon, mal weit weg",
                    "Sometimes close, sometimes far from the mic",
                ),
            ),
        ],
    },
    Question {
        id: "problems",
        title: t("Bekannte Probleme?", "Known problems?"),
        multi: true,
        choices: &[
            c(
                "hum",
                t("Brummen", "Hum"),
                t("Netzbrummen mit 50/60 Hz", "Mains hum at 50/60 Hz"),
            ),
            c(
                "hiss",
                t("Starkes Rauschen", "Heavy hiss"),
                t("Gleichmäßiges Grundrauschen", "Steady background noise"),
            ),
            c(
                "reverb",
                t("Hall / Echo", "Reverb / echo"),
                t("Nachhall nach den Wörtern", "Tails after words"),
            ),
            c(
                "sibilance",
                t("Scharfe S-Laute", "Harsh sibilants"),
                t("Zischlaute stechen heraus", "S and Sh sounds stand out"),
            ),
            c(
                "handling",
                t(
                    "Klicks / Tastatur / Griffgeräusche",
                    "Clicks / keyboard / handling noise",
                ),
                t(
                    "Kurze tieffrequente oder harte Störgeräusche",
                    "Short low-frequency or sharp noises",
                ),
            ),
        ],
    },
    Question {
        id: "style",
        title: t("Wie soll es klingen?", "How should it sound?"),
        multi: false,
        choices: &[
            c(
                "natural",
                t("Natürlich", "Natural"),
                t(
                    "Raumton bleibt, Dynamik bleibt lebendig",
                    "Room tone stays, dynamics stay lively",
                ),
            ),
            c(
                "punchy",
                t("Kräftig", "Punchy"),
                t(
                    "Pausen fast still, dichter, präsenter",
                    "Near-silent pauses, denser, more present",
                ),
            ),
        ],
    },
    Question {
        id: "target",
        title: t("Wohin soll die Datei?", "Where is the file going?"),
        multi: false,
        choices: &[
            c(
                "podcast",
                t(
                    "Podcast / Streaming (−16 LUFS)",
                    "Podcast / streaming (−16 LUFS)",
                ),
                t(
                    "Gängiger Wert der Podcast-Plattformen",
                    "Common value of podcast platforms",
                ),
            ),
            c(
                "online-video",
                t(
                    "Online-Video / Social Media (−14 LUFS)",
                    "Online video / social media (−14 LUFS)",
                ),
                t(
                    "Plattformen normalisieren meist auf −14",
                    "Platforms usually normalize to −14",
                ),
            ),
            c(
                "broadcast",
                t(
                    "Rundfunk (EBU R128, −23 LUFS)",
                    "Broadcast (EBU R128, −23 LUFS)",
                ),
                t("Radio und Fernsehen in Europa", "Radio and TV in Europe"),
            ),
            c(
                "audiobook",
                t(
                    "Hörbuch (ACX, RMS −20 dBFS)",
                    "Audiobook (ACX, RMS −20 dBFS)",
                ),
                t(
                    "RMS-Messung, Spitzen unter −3 dBTP, Rauschteppich unter −60 dBFS",
                    "RMS measurement, peaks below −3 dBTP, noise floor below −60 dBFS",
                ),
            ),
        ],
    },
    Question {
        id: "channels",
        title: t("Ausgabe", "Output"),
        multi: false,
        choices: &[
            c(
                "same",
                t("Wie die Aufnahme", "Same as the recording"),
                t(
                    "Stereo bleibt Stereo, Mono bleibt Mono",
                    "Stereo stays stereo, mono stays mono",
                ),
            ),
            c(
                "mono",
                t("Mono", "Mono"),
                t(
                    "Auf Mono mischen; das Lautheitsziel sinkt um 3 LU (wie bei Mono-Podcasts üblich)",
                    "Mix down to mono; the loudness target drops by 3 LU (usual for mono podcasts)",
                ),
            ),
        ],
    },
];

/// Antworten, je Frage die Kennungen der gewählten Antworten.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answers {
    pub material: &'static str,
    pub place: &'static str,
    pub levels: &'static str,
    pub problems: Vec<&'static str>,
    pub style: &'static str,
    pub target: &'static str,
    pub channels: &'static str,
}

impl Default for Answers {
    fn default() -> Self {
        Answers {
            material: "speech",
            place: "room",
            levels: "even",
            problems: Vec::new(),
            style: "natural",
            target: "podcast",
            channels: "same",
        }
    }
}

impl Answers {
    /// Aus Kennungen je Frage (`("place", "outdoor")`); Mehrfachwerte stehen
    /// durch Komma getrennt. Unbekanntes ist ein Fehler.
    pub fn from_pairs(pairs: &[(&str, &str)]) -> Result<Answers, String> {
        let mut a = Answers::default();
        for (q, v) in pairs {
            let question = QUESTIONS
                .iter()
                .find(|x| x.id == *q)
                .ok_or_else(|| format!("unbekannte Frage „{q}“"))?;
            let ids: Vec<&'static str> = v
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| {
                    question
                        .choices
                        .iter()
                        .find(|ch| ch.id == s)
                        .map(|ch| ch.id)
                        .ok_or_else(|| {
                            format!(
                                "Frage „{q}“: unbekannte Antwort „{s}“ (möglich: {})",
                                question
                                    .choices
                                    .iter()
                                    .map(|c| c.id)
                                    .collect::<Vec<_>>()
                                    .join(", ")
                            )
                        })
                })
                .collect::<Result<_, _>>()?;
            if !question.multi && ids.len() != 1 {
                return Err(format!("Frage „{q}“ erwartet genau eine Antwort"));
            }
            match *q {
                "material" => a.material = ids[0],
                "place" => a.place = ids[0],
                "levels" => a.levels = ids[0],
                "problems" => a.problems = ids,
                "style" => a.style = ids[0],
                "target" => a.target = ids[0],
                "channels" => a.channels = ids[0],
                _ => unreachable!(),
            }
        }
        Ok(a)
    }

    fn has(&self, problem: &str) -> bool {
        self.problems.contains(&problem)
    }
}

/// Eine vom Assistenten geänderte Einstellung.
#[derive(Debug, Clone)]
pub struct Change {
    pub key: &'static str,
    pub value: String,
    pub why: Text,
}

/// Vorschlag des Assistenten.
#[derive(Debug, Clone)]
pub struct Recommendation {
    /// Eingebautes Ausgangs-Preset.
    pub base: &'static str,
    pub settings: Settings,
    /// Änderungen gegenüber dem Ausgangs-Preset, in Reihenfolge der Kette.
    pub changes: Vec<Change>,
    /// Hinweise, die keine Einstellung betreffen (z. B. „Hörtest empfohlen“).
    pub notes: Vec<Text>,
}

struct Builder {
    base: Settings,
    s: Settings,
    changes: Vec<Change>,
}

impl Builder {
    /// Wert setzen. Vermerkt wird nur die Abweichung vom Ausgangs-Preset; ein
    /// späterer Eintrag zum selben Schlüssel ersetzt den früheren.
    fn set(&mut self, key: &'static str, v: impl Into<toml::Value>, why: Text) {
        let v: toml::Value = v.into();
        self.s
            .set_value(key, v.clone())
            .unwrap_or_else(|e| panic!("Assistent: {key}: {e}"));
        self.changes.retain(|c| c.key != key);
        if self.base.get_value(key).as_ref() != self.s.get_value(key).as_ref() {
            self.changes.push(Change {
                key,
                value: display(&v),
                why,
            });
        }
    }
}

fn display(v: &toml::Value) -> String {
    match v {
        toml::Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// Schlüssel in der Reihenfolge der Verarbeitungskette (für die Anzeige).
fn chain_order(key: &str) -> usize {
    crate::params::PARAMS
        .iter()
        .position(|p| p.key == key)
        .unwrap_or(usize::MAX)
}

/// Einstellungen für die Antworten.
pub fn recommend(a: &Answers) -> Recommendation {
    let music = a.material == "music";
    let base = match a.material {
        "music" => "music-live",
        "video" => "video-outdoor",
        _ if a.place == "hall" || a.has("reverb") => "room-dereverb",
        _ => "podcast-natural",
    };
    let start = Settings::preset(base).expect("eingebautes Preset");
    let mut b = Builder {
        base: start.clone(),
        s: start,
        changes: Vec::new(),
    };
    let mut notes: Vec<Text> = Vec::new();

    // ---- Ort
    if !music {
        match a.place {
            "studio" => {
                b.set(
                    "highpass.frequency_hz",
                    60.0,
                    t(
                        "Studio: wenig Rumpeln, Stimme bleibt voll",
                        "Studio: little rumble, voice stays full",
                    ),
                );
                if base == "podcast-natural" {
                    b.set(
                        "denoise.ai_reduction_db",
                        30.0,
                        t(
                            "Studio: wenig Rauschen, sanfte Absenkung klingt natürlicher",
                            "Studio: little noise, gentle reduction sounds more natural",
                        ),
                    );
                }
            }
            "outdoor" => {
                b.set(
                    "highpass.frequency_hz",
                    100.0,
                    t(
                        "Draußen: Wind und Trittschall entfernen",
                        "Outdoors: remove wind and footfall rumble",
                    ),
                );
                b.set(
                    "knock.reduction_db",
                    20.0,
                    t(
                        "Draußen: Griffgeräusche stärker absenken",
                        "Outdoors: reduce handling noise more",
                    ),
                );
            }
            "room" if base == "podcast-natural" => {
                b.set(
                    "dereverb.enabled",
                    true,
                    t(
                        "Wohnung/Büro: leichter Raumhall",
                        "Home/office: light room reverb",
                    ),
                );
                b.set(
                    "dereverb.preset",
                    "mild",
                    t(
                        "Schonende Stufe: wenig Eingriff in die Sprache",
                        "Gentle setting: little impact on the voice",
                    ),
                );
            }
            _ => {}
        }
    }

    // ---- Pegel (nur Sprache)
    if !music {
        match a.levels {
            // Mehrere Sprecher sind nie „gleichmäßig“: dort bleibt der volle Leveler
            // (Szenarientest Interview: Sprecher 12 dB auseinander, LRA 13 → 6 LU).
            "even" if a.material != "dialogue" => {
                b.set(
                    "leveler.strength",
                    0.7,
                    t(
                        "Gleichmäßiger Pegel: sanft angleichen, bleibt lebendig",
                        "Even level: gentle leveling, stays lively",
                    ),
                );
                b.set(
                    "compressor.amount",
                    0.3,
                    t(
                        "Gleichmäßiger Pegel: leichte Kompression",
                        "Even level: light compression",
                    ),
                );
            }
            "varies-a-lot" => {
                b.set(
                    "leveler.strength",
                    1.3,
                    t(
                        "Starke Pegelwechsel: überkorrigieren, damit leise Stellen mithalten",
                        "Large level swings: overcorrect so quiet passages keep up",
                    ),
                );
                b.set(
                    "compressor.amount",
                    0.5,
                    t(
                        "Starke Pegelwechsel: Spitzen abfangen",
                        "Large level swings: catch peaks",
                    ),
                );
            }
            _ => {}
        }
    }

    // ---- Stil
    if !music && a.style == "punchy" {
        b.set(
            "gate.enabled",
            true,
            t("Kräftig: Pausen fast still", "Punchy: near-silent pauses"),
        );
        b.set(
            "gate.floor_dbfs",
            -60.0,
            t("Pausenpegel −60 dBFS", "Pause level −60 dBFS"),
        );
        b.set(
            "compressor.amount",
            0.6,
            t("Kräftig: dichter (≈ 2:1)", "Punchy: denser (≈ 2:1)"),
        );
        b.set(
            "highpass.frequency_hz",
            b.s.highpass.frequency_hz.max(80.0),
            t("Kräftig: schlankerer Bass", "Punchy: leaner bass"),
        );
    }

    // ---- Probleme
    if a.has("hum") {
        b.set(
            "hum.enabled",
            true,
            t(
                "Brummen: Kerbfilter auf Netzfrequenz und Obertöne",
                "Hum: notch filters on mains frequency and harmonics",
            ),
        );
        b.set(
            "hum.harmonics",
            "all",
            t(
                "Alle Obertöne bis 1 kHz filtern",
                "Filter all harmonics up to 1 kHz",
            ),
        );
    }
    if a.has("hiss") && !music {
        b.set(
            "denoise.enabled",
            true,
            t("Rauschen: Rauschreduktion an", "Hiss: noise reduction on"),
        );
        b.set(
            "denoise.ai_reduction_db",
            100.0,
            t(
                "Rauschen: KI ohne Begrenzung der Absenkung",
                "Hiss: AI without a limit on reduction",
            ),
        );
    }
    if a.has("hiss") && music {
        notes.push(t(
            "Rauschen bei Musik wird nicht entfernt: Rauschreduktion verbiegt Klang und Tonhöhen deutlich. Besser an der Quelle lösen oder gezielt mit spektralem Profil nacharbeiten.",
            "Hiss in music is not removed: noise reduction distorts tone and pitch noticeably. Better fix it at the source or work on it selectively with a spectral profile.",
        ));
    }
    if a.has("reverb") && !music {
        b.set(
            "dereverb.enabled",
            true,
            t("Hall/Echo: Enthallung an", "Reverb/echo: dereverb on"),
        );
        let step = if a.place == "hall" {
            DereverbPreset::Strong
        } else {
            DereverbPreset::Medium
        };
        b.set(
            "dereverb.preset",
            match step {
                DereverbPreset::Strong => "strong",
                _ => "medium",
            },
            t("Stufe nach Raum und Problem", "Setting by room and problem"),
        );
    }
    if a.place == "hall" && !music && !a.has("reverb") {
        b.set(
            "dereverb.preset",
            "medium",
            t(
                "Halliger Raum: mittlere Stufe",
                "Reverberant space: medium setting",
            ),
        );
    }
    if a.has("sibilance") && !music {
        b.set(
            "deesser.enabled",
            true,
            t(
                "Scharfe S-Laute: De-Esser an",
                "Harsh sibilants: de-esser on",
            ),
        );
    }
    if a.has("handling") && !music {
        b.set(
            "knock.enabled",
            true,
            t(
                "Klicks/Griffgeräusche erkennen und absenken",
                "Detect and reduce clicks/handling noise",
            ),
        );
        let r = b.s.knock.reduction_db.max(20.0);
        b.set(
            "knock.reduction_db",
            r,
            t(
                "Absenkung der Tiefen in Störgeräuschen: 20 dB",
                "Low-end reduction in noises: 20 dB",
            ),
        );
    }
    if a.has("handling") && music {
        notes.push(t(
            "Klicks und Griffgeräusche werden bei Musik nicht abgesenkt (die Erkennung hält Bass und Schlagzeug für Störgeräusche).",
            "Clicks and handling noise are not reduced in music (detection would mistake bass and drums for noise).",
        ));
    }
    if a.has("hum") && music {
        notes.push(t(
            "Der Brummfilter wurde eingeschaltet. Bei Musik mit Bass um 50/100 Hz prüfen, ob er Basstöne mit abschneidet.",
            "The hum filter was switched on. For music with bass around 50/100 Hz, check that it does not cut bass notes.",
        ));
    }

    // ---- Ziel
    let mono = a.channels == "mono";
    let mono_offset = if mono { -3.0 } else { 0.0 };
    match a.target {
        "podcast" => {
            b.set(
                "loudness.target_lufs",
                -16.0 + mono_offset,
                t(
                    "Podcast/Streaming: −16 LUFS (Mono −19)",
                    "Podcast/streaming: −16 LUFS (mono −19)",
                ),
            );
        }
        "online-video" => {
            b.set(
                "loudness.target_lufs",
                -14.0 + mono_offset,
                t(
                    "Online-Video: −14 LUFS, wie die Plattformen normalisieren",
                    "Online video: −14 LUFS, as platforms normalize",
                ),
            );
        }
        "broadcast" => {
            b.set(
                "loudness.target_lufs",
                -23.0 + mono_offset,
                t(
                    "Rundfunk: EBU R128, −23 LUFS",
                    "Broadcast: EBU R128, −23 LUFS",
                ),
            );
        }
        "audiobook" => {
            b.set(
                "loudness.measure",
                "rms",
                t(
                    "ACX misst RMS statt Lautheit",
                    "ACX measures RMS instead of loudness",
                ),
            );
            b.set(
                "loudness.target_rms_dbfs",
                -20.0,
                t(
                    "ACX: −23 bis −18 dBFS, Mitte −20",
                    "ACX: −23 to −18 dBFS, midpoint −20",
                ),
            );
            b.set(
                "limiter.ceiling_dbtp",
                -3.0,
                t("ACX: Spitzen unter −3 dBTP", "ACX: peaks below −3 dBTP"),
            );
            if !music {
                b.set(
                    "gate.enabled",
                    true,
                    t(
                        "ACX: Rauschteppich unter −60 dBFS",
                        "ACX: noise floor below −60 dBFS",
                    ),
                );
                b.set(
                    "gate.floor_dbfs",
                    -65.0,
                    t(
                        "Pausenpegel −65 dBFS (ACX-Grenze −60 plus Reserve)",
                        "Pause level −65 dBFS (ACX limit −60 plus margin)",
                    ),
                );
            }
        }
        _ => {}
    }
    if mono {
        b.set("output.mono", true, t("Ausgabe in Mono", "Mono output"));
    }

    if music && a.target == "online-video" {
        notes.push(t(
            "Bei dynamischer Musik wird ein lauteres Ziel (−14 LUFS) vom Limiter erkauft: Im Szenarientest sank der Lautheitsumfang um ≈ 4 LU, bei −16 LUFS um ≈ 1,5 LU.",
            "With dynamic music a louder target (−14 LUFS) is paid for by the limiter: in the scenario test loudness range dropped by ≈ 4 LU, by ≈ 1.5 LU at −16 LUFS.",
        ));
    }

    // ---- Nachbemerkungen
    notes.push(t(
        "Ein Vorschlag ist ein Ausgangspunkt: Mit der A/B-Vorschau gegen das Original hören und bei Bedarf einzelne Regler nachziehen.",
        "A suggestion is a starting point: compare with the original in the A/B preview and adjust individual controls if needed.",
    ));
    if !music && b.s.ai_denoise() {
        notes.push(t(
            "Die KI-Rauschminderung ist für Sprache gedacht; bei Musik oder Gesang bitte ausschalten.",
            "AI noise reduction is made for speech; switch it off for music or singing.",
        ));
    }

    b.changes.sort_by_key(|c| chain_order(c.key));
    debug_assert!(
        b.s.validate().is_ok(),
        "Assistent erzeugt ungültige Einstellungen"
    );
    Recommendation {
        base,
        settings: b.s,
        changes: b.changes,
        notes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ans(pairs: &[(&str, &str)]) -> Answers {
        Answers::from_pairs(pairs).unwrap()
    }

    #[test]
    fn every_combination_is_valid_and_explained() {
        let q = |id: &str| QUESTIONS.iter().find(|q| q.id == id).unwrap();
        let problem_sets: [&[&str]; 6] = [
            &[],
            &["hum"],
            &["hiss", "reverb"],
            &["sibilance", "handling"],
            &["hum", "hiss", "reverb", "sibilance", "handling"],
            &["reverb"],
        ];
        let mut n = 0;
        for m in q("material").choices {
            for p in q("place").choices {
                for l in q("levels").choices {
                    for s in q("style").choices {
                        for tg in q("target").choices {
                            for ch in q("channels").choices {
                                for pr in problem_sets {
                                    let a = ans(&[
                                        ("material", m.id),
                                        ("place", p.id),
                                        ("levels", l.id),
                                        ("style", s.id),
                                        ("target", tg.id),
                                        ("channels", ch.id),
                                        ("problems", &pr.join(",")),
                                    ]);
                                    let r = recommend(&a);
                                    r.settings
                                        .validate()
                                        .unwrap_or_else(|e| panic!("{a:?}: {e}"));
                                    for c in &r.changes {
                                        assert!(!c.why.de.is_empty() && !c.why.en.is_empty());
                                        assert!(crate::params::param(c.key).is_some(), "{}", c.key);
                                    }
                                    // Jede Änderung ist wirklich eine Abweichung vom Ausgangs-Preset.
                                    let base = Settings::preset(r.base).unwrap();
                                    for c in &r.changes {
                                        assert_ne!(
                                            base.get_value(c.key),
                                            r.settings.get_value(c.key),
                                            "{}: keine Änderung",
                                            c.key
                                        );
                                    }
                                    n += 1;
                                }
                            }
                        }
                    }
                }
            }
        }
        assert_eq!(n, 4 * 4 * 3 * 2 * 4 * 2 * 6);
    }

    #[test]
    fn music_never_gets_speech_processing() {
        for place in ["studio", "room", "hall", "outdoor"] {
            for levels in ["even", "varies", "varies-a-lot"] {
                for style in ["natural", "punchy"] {
                    let a = ans(&[
                        ("material", "music"),
                        ("place", place),
                        ("levels", levels),
                        ("style", style),
                        ("problems", "hiss,reverb,sibilance,handling"),
                    ]);
                    let s = recommend(&a).settings;
                    assert!(
                        !s.denoise.enabled,
                        "{place}/{levels}/{style}: Rauschreduktion"
                    );
                    assert!(!s.leveler.active() && !s.compressor.active() && !s.gate.enabled);
                    assert!(!s.dereverb.enabled && !s.deesser.enabled && !s.knock.enabled);
                }
            }
        }
    }

    #[test]
    fn answers_map_to_stages() {
        let r = recommend(&ans(&[("place", "hall")]));
        assert_eq!(r.base, "room-dereverb");
        assert!(r.settings.dereverb.enabled);
        assert_eq!(r.settings.dereverb.preset, DereverbPreset::Medium);

        let r = recommend(&ans(&[("place", "hall"), ("problems", "reverb")]));
        assert_eq!(r.settings.dereverb.preset, DereverbPreset::Strong);

        let r = recommend(&ans(&[("problems", "sibilance,hum")]));
        assert!(r.settings.deesser.enabled && r.settings.hum.enabled);

        let r = recommend(&ans(&[("material", "video"), ("levels", "varies-a-lot")]));
        assert_eq!(r.base, "video-outdoor");
        assert_eq!(r.settings.leveler.strength, 1.3);

        let r = recommend(&ans(&[("place", "outdoor")]));
        assert!(r.settings.highpass.frequency_hz >= 100.0);

        let r = recommend(&ans(&[("style", "punchy")]));
        assert!(r.settings.gate.enabled && r.settings.compressor.amount >= 0.6);
    }

    #[test]
    fn dialogue_keeps_the_full_leveler() {
        let r = recommend(&ans(&[("material", "dialogue"), ("levels", "even")]));
        assert_eq!(r.settings.leveler.strength, 1.0);
        let r = recommend(&ans(&[("material", "speech"), ("levels", "even")]));
        assert_eq!(r.settings.leveler.strength, 0.7);
    }

    #[test]
    fn targets_and_mono() {
        let s = |pairs: &[(&str, &str)]| recommend(&ans(pairs)).settings;
        assert_eq!(s(&[]).loudness.target_lufs, -16.0);
        assert_eq!(s(&[("channels", "mono")]).loudness.target_lufs, -19.0);
        assert!(s(&[("channels", "mono")]).output.mono);
        assert_eq!(s(&[("target", "broadcast")]).loudness.target_lufs, -23.0);
        assert_eq!(s(&[("target", "online-video")]).loudness.target_lufs, -14.0);
        let acx = s(&[("target", "audiobook")]);
        assert_eq!(acx.loudness.measure, crate::settings::LoudnessMeasure::Rms);
        assert_eq!(acx.loudness.target_rms_dbfs, -20.0);
        assert_eq!(acx.limiter.ceiling_dbtp, -3.0);
        assert!(acx.gate.enabled && acx.gate.floor_dbfs <= -63.0);
    }

    #[test]
    fn default_answers_stay_close_to_the_default_preset() {
        let r = recommend(&Answers::default());
        assert_eq!(r.base, "podcast-natural");
        // „Wohnung/Büro, gleichmäßig, natürlich, Podcast“: nur wenige, begründete Änderungen.
        assert!(
            r.changes.len() <= 5,
            "{:?}",
            r.changes.iter().map(|c| c.key).collect::<Vec<_>>()
        );
    }

    #[test]
    fn unknown_answers_are_errors() {
        assert!(Answers::from_pairs(&[("ort", "studio")]).is_err());
        let e = Answers::from_pairs(&[("place", "mond")]).unwrap_err();
        assert!(e.contains("mond") && e.contains("studio"));
        assert!(Answers::from_pairs(&[("place", "studio,room")]).is_err());
        assert!(Answers::from_pairs(&[("problems", "hum,hiss")]).is_ok());
    }
}
