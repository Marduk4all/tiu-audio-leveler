//! Barrierefreiheit: Jedes Bedienelement hat einen Namen für Screenreader
//! (AccessKit). egui_kittest prüft das bei jedem Schritt und bricht sonst ab.
//! Geprüft wird in beiden Sprachen, mit jeder Einstellungsgruppe einmal aufgeklappt.

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use tiu_audio_leveler_gui::app::App;
use tiu_audio_leveler_gui::i18n::Lang;
use tiu_audio_leveler_pipeline::{PARAM_GROUPS, PARAMS};

fn harness(lang: Lang) -> Harness<'static, App> {
    Harness::builder()
        .with_size(egui::vec2(600.0, 2400.0))
        // Geprüft wird die Beschriftung, nicht die Schriften des CI-Rechners.
        .allow_missing_glyphs()
        .build_eframe(move |cc| {
            // Wie in der echten App: fehlende Zeichen aus Systemschriften.
            cc.egui_ctx.add_font_provider(std::sync::Arc::new(
                egui_system_font_provider::SystemFontProvider::new(),
            ));
            let mut app = App::new(cc);
            app.lang = lang;
            app
        })
}

#[test]
fn every_control_has_an_accessible_name() {
    for lang in [Lang::En, Lang::De] {
        let mut h = harness(lang);
        h.run_steps(2);
        // Das Menü „Verarbeitungsstufen“ ist zu; die Gruppen darin klappen als
        // Ziehharmonika (nur eine offen), also Gruppe für Gruppe prüfen.
        h.get_by_label(lang.t("Verarbeitungsstufen", "Processing stages"))
            .click();
        h.run_steps(2);
        let fine = lang.t("Feineinstellungen", "Fine tuning");
        for group in PARAM_GROUPS {
            h.get_by_label(lang.group(group)).click();
            h.run_steps(2);
            // „Feineinstellungen“ der offenen Gruppe aufklappen.
            loop {
                let closed = h
                    .query_all_by_label(fine)
                    .find(|n| n.accesskit_node().data().is_expanded() == Some(false));
                let Some(node) = closed else { break };
                node.click();
                h.run_steps(2);
            }
            h.run_steps(2);
            for p in PARAMS.iter().filter(|p| p.group == group) {
                let label = lang.param(p).0;
                assert!(
                    h.query_all_by_label(label).next().is_some(),
                    "{lang:?}: Parameter {} ({label}) nicht sichtbar",
                    p.key
                );
            }
        }
    }
}

/// Auch der Vorschau-Abschnitt mit fertiger Vorschau: Dateiauswahl, Abspielen,
/// A/B, Lautheitsabgleich und Wellenform haben Namen.
#[test]
fn preview_controls_have_accessible_names() {
    let dir = tiu_audio_leveler_testkit::temp_dir("gui-a11y-preview");
    let wav = dir.join("talk.wav");
    tiu_audio_leveler_testkit::write_wav(
        &wav,
        48_000,
        tiu_audio_leveler_io::SampleFormat::Int24,
        &tiu_audio_leveler_testkit::speechlike(48_000, 1, -32.0, 4.0, 5),
    );
    for lang in [Lang::En, Lang::De] {
        let mut h = harness(lang);
        h.state_mut().add_inputs([wav.clone()]);
        h.run_steps(2);
        h.get_by_label(lang.t("Vorschau berechnen", "Calculate preview"))
            .click();
        h.run_steps(1);
        assert!(h.state().is_previewing(), "Vorschau startet nicht");
        let t0 = std::time::Instant::now();
        while !h.state().has_preview() && t0.elapsed().as_secs() < 60 {
            std::thread::sleep(std::time::Duration::from_millis(30));
            h.run_steps(1);
        }
        assert!(h.state().has_preview(), "Vorschau nicht fertig");
        h.run_steps(2);
        for label in [
            lang.t("A  Original", "A  Original"),
            lang.t("B  Bearbeitet", "B  Processed"),
            lang.t("▶ Abspielen", "▶ Play"),
            lang.t(
                "Wellenform: Original oben, Ergebnis unten",
                "Waveform: original at the top, result at the bottom",
            ),
        ] {
            assert!(
                h.query_all_by_label(label).next().is_some(),
                "{lang:?}: {label} fehlt"
            );
        }
        // Nach dem Berechnen ist gleich das Ergebnis (B) ausgewählt.
        let b = h.get_by_label(lang.t("B  Bearbeitet", "B  Processed"));
        assert_eq!(
            b.accesskit_node().data().toggled(),
            Some(egui::accesskit::Toggled::True),
            "{lang:?}: B nicht gewählt"
        );
        h.get_by_label(lang.t("A  Original", "A  Original")).click();
        h.run_steps(2);
    }
}

#[test]
fn preset_wizard_is_accessible_and_applies() {
    for lang in [Lang::En, Lang::De] {
        let mut h = harness(lang);
        h.run_steps(2);
        h.get_by_label(lang.t("Assistent…", "Wizard…")).click();
        h.run_steps(3);
        // Alle Fragen und Antworten sind benannt (kittest prüft jeden Schritt).
        h.get_by_label(lang.t("Wo wurde aufgenommen?", "Where was it recorded?"));
        h.get_by_label_contains(lang.t("Musik / Konzert", "Music / concert"))
            .click();
        h.run_steps(2);
        h.get_by_label_contains(lang.t("Brummen", "Hum")).click();
        h.run_steps(2);
        h.get_by_label(lang.t("Übernehmen", "Apply")).click();
        h.run_steps(3);
        h.get_by_label_contains(lang.t(
            "Vorschlag des Assistenten übernommen",
            "Wizard suggestion applied",
        ));
    }
}
