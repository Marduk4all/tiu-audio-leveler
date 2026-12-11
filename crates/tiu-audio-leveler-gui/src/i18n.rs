//! Sprache der Oberfläche: Englisch (Standard) oder Deutsch.
//!
//! Die Texte der Pipeline (Parameter, Gruppen, Presets, Durchgänge) sind
//! deutsch; hier stehen die englischen Fassungen, nach Schlüssel bzw.
//! deutschem Text. Ein Test stellt sicher, dass nichts fehlt.

use tiu_audio_leveler_pipeline::ParamSpec;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    En,
    De,
}

impl Lang {
    /// Text in der gewählten Sprache.
    pub fn t(self, de: &'static str, en: &'static str) -> &'static str {
        match self {
            Lang::De => de,
            Lang::En => en,
        }
    }

    /// Bezeichnung und Hilfetext eines Parameters.
    pub fn param(self, p: &ParamSpec) -> (&'static str, &'static str) {
        match self {
            Lang::De => (p.label, p.help),
            Lang::En => param_en(p.key).unwrap_or((p.label, p.help)),
        }
    }

    /// Gruppe (Stufe der Kette).
    pub fn group(self, de: &'static str) -> &'static str {
        match self {
            Lang::De => de,
            Lang::En => group_en(de).unwrap_or(de),
        }
    }

    /// Bezeichnung eines Auswahlwerts.
    pub fn choice(self, de: &'static str) -> &'static str {
        match self {
            Lang::De => de,
            Lang::En => choice_en(de).unwrap_or(de),
        }
    }

    /// Kurzbeschreibung eines eingebauten Presets.
    pub fn preset(self, name: &str) -> &'static str {
        match self {
            Lang::De => tiu_audio_leveler_pipeline::preset_description(name),
            Lang::En => preset_en(name),
        }
    }

    /// Durchgang (Analyse, Messen, Rendern).
    pub fn pass(self, de: &'static str) -> &'static str {
        match (self, de) {
            (Lang::En, "Analyse") => "Analyzing",
            (Lang::En, "Messen") => "Measuring",
            (Lang::En, "Rendern") => "Rendering",
            (Lang::En, "KI-Entrauschen") => "AI noise reduction",
            _ => de,
        }
    }
}

fn group_en(de: &str) -> Option<&'static str> {
    Some(match de {
        "Brummfilter" => "Hum removal",
        "Hochpass" => "High-pass",
        "Rauschreduktion" => "Noise reduction",
        "Knackser" => "Handling noise",
        "Enthallung" => "Dereverb",
        "Leveler" => "Leveler",
        "Pausen-Absenkung" => "Pause gate",
        "Kompressor" => "Compressor",
        "De-Esser" => "De-esser",
        "Lautheit" => "Loudness",
        "Limiter" => "Limiter",
        "Ausgabe" => "Output",
        _ => return None,
    })
}

fn choice_en(de: &str) -> Option<&'static str> {
    Some(match de {
        "Spektral (schnell, mit Rauschprofil)" => "Spectral (fast, noise profile)",
        "KI (DeepFilterNet3, langsamer)" => "AI (DeepFilterNet3, slower)",
        "Automatisch (Modell entscheidet)" => "Automatic (model decides)",
        "Weich (nie „nichts tun“)" => "Smooth (never “do nothing”)",
        "Immer volle Verarbeitung" => "Always full processing",
        "Immer nur Gain-Stufe" => "Always gain stage only",
        "Wiener (weniger Musical Noise)" => "Wiener (less musical noise)",
        "Power Subtraction (klassisch)" => "Power subtraction (classic)",
        "getrimmtes Mittel" => "trimmed mean",
        "Mittel" => "mean",
        "Median" => "median",
        "automatisch" => "automatic",
        "durchgehend" => "always on",
        "schonend" => "gentle",
        "mittel" => "medium",
        "stark" => "strong",
        "erkannte" => "detected",
        "alle bis 1 kHz" => "all up to 1 kHz",
        "50 Hz" => "50 Hz",
        "WAV" => "WAV",
        "FLAC" => "FLAC",
        "MP3" => "MP3",
        "AAC (M4A)" => "AAC (M4A)",
        "Opus" => "Opus",
        "60 Hz" => "60 Hz",
        "pro Datei" => "per file",
        "Gesamtlautheit (LUFS)" => "overall loudness (LUFS)",
        "Dialog-Lautheit (nur Sprache)" => "dialog loudness (speech only)",
        "Effektivwert (RMS, dBFS)" => "RMS (dBFS)",
        "Album (ein Gain für alle)" => "album (one gain for all)",
        "wie Eingabe" => "same as input",
        "16 bit" => "16 bit",
        "24 bit" => "24 bit",
        "32 bit float" => "32 bit float",
        "automatisch (nur 16 bit)" => "automatic (16 bit only)",
        "an" => "on",
        "aus" => "off",
        _ => return None,
    })
}

fn preset_en(name: &str) -> &'static str {
    match name {
        "podcast-natural" => {
            "Default for speech, −16 LUFS: AI noise reduction, hum filter, high-pass 70 Hz, leveler 100 %, light compression. Pauses stay natural; no dereverb, no de-esser."
        }
        "podcast-mono" => {
            "Like podcast-natural, but −19 LUFS for mono files (as loud as stereo at −16). Does not mix stereo down to mono by itself."
        }
        "podcast-punchy" => {
            "Punchy, −16 LUFS: near-silent pauses (−60 dBFS), leveler 130 %, compressor 60 %, high-pass 80 Hz. Less room tone, less natural; no dereverb."
        }
        "broadcast-r128" => {
            "Broadcast, −23 LUFS (EBU R128): same processing as podcast-natural, just quieter. No pause lowering, no de-esser."
        }
        "ai-denoise-only" => {
            "AI noise reduction and hum filter (if hum is detected) only. Level, dynamics and tone are otherwise untouched: no leveler, no compressor, no normalization, no high-pass."
        }
        "room-dereverb" => {
            "Like podcast-natural, plus automatic dereverb (medium) for home, office, reverberant rooms. Speech sounds slightly drier; not for music."
        }
        "video-outdoor" => {
            "Phone and outdoors, −16 LUFS: high-pass 90 Hz against wind, AI noise reduction, leveler 130 %, compressor 50 %, de-esser. No dereverb, no pause lowering."
        }
        "music-live" => {
            "Music and live recordings, −16 LUFS: only high-pass 30 Hz, normalization and limiter. No noise reduction, no leveler, no compressor, no hum filter: sound and dynamics stay."
        }
        _ => "",
    }
}

fn param_en(key: &str) -> Option<(&'static str, &'static str)> {
    Some(match key {
        "hum.enabled" => (
            "Hum removal on",
            "Removes mains hum with narrow filters. With “automatic” only if hum is detected.",
        ),
        "hum.frequency" => (
            "Mains frequency",
            "50 Hz in Europe, 60 Hz in the Americas. A fixed choice always filters.",
        ),
        "hum.harmonics" => (
            "Harmonics",
            "Which overtones are filtered: those measured in the material or, once hum is detected, all multiples of the mains frequency up to 1 kHz.",
        ),
        "hum.bandwidth_hz" => (
            "Filter width",
            "Width of each notch. Wider = tolerates drifting hum, removes more of the signal.",
        ),
        "dereverb.enabled" => (
            "Dereverb on",
            "Suppresses the late reverberation of the room (reverb tails after words). In automatic mode the analysis detects where and how strongly reverb is present.",
        ),
        "dereverb.mode" => (
            "Mode",
            "Automatic: the stage switches on and off with the detected reverb; dry passages stay untouched. Always on: the strength applies to the whole file.",
        ),
        "dereverb.preset" => (
            "Effect",
            "Gentle intervenes little in the speech. Strong removes reverb tails almost completely, but lowers the speech level by a few dB and can be audible.",
        ),
        "dereverb.amount" => (
            "Strength",
            "100 % = effect of the chosen level. Above 100 % it overshoots: the reduction gets deeper, even below the level's limit. Higher removes more reverb, but sounds drier and more artificial.",
        ),
        "dereverb.t60_s" => (
            "Reverb time",
            "0 = detect from the recording. A fixed value (from 0.1 s) overrides the detection, e.g. if it is off for very short or noisy material.",
        ),
        "highpass.enabled" => (
            "High-pass on",
            "Removes rumble and footstep noise below the cutoff frequency.",
        ),
        "highpass.frequency_hz" => (
            "Cutoff frequency",
            "Higher = leaner; above ≈ 100 Hz deep voices lose warmth.",
        ),
        "denoise.enabled" => (
            "Noise reduction on",
            "Noise reduction on or off. Off: no handling-noise reduction either. Pick the method (AI or spectral) below; each method has its own group of settings.",
        ),
        "denoise.engine" => (
            "Method",
            "AI also removes short noises (keyboard, clicks) and changing noise, but needs far more processing time (≈ 10× real time per core). Good for speech, not for music.",
        ),
        "denoise.ai_reduction_db" => (
            "AI: max. reduction",
            "Only with the AI method. 100 = unlimited; lower keeps some room sound and sounds more natural.",
        ),
        "denoise.ai_mode" => (
            "AI: switching behavior",
            "The model switches per frame between a zero mask (noise only), full processing, gain stage only and “clean, do nothing”. If it sounds choppy: “Smooth” never lets signal pass untouched; “Always full processing” never switches (leaves more residual noise in pauses); “Always gain stage only” is gentlest but less thorough.",
        ),
        "denoise.reduction_db" => (
            "Max. reduction",
            "Less noise; above ≈ 15–18 dB “bubbly” artifacts and duller speech become likely.",
        ),
        "denoise.gain_rule" => (
            "Gain rule",
            "Wiener filter with decision-directed estimation sounds calmer.",
        ),
        "denoise.oversubtraction" => (
            "Oversubtraction",
            "How much the noise profile is overestimated. Higher = more thorough, but more artifacts.",
        ),
        "denoise.floor" => (
            "Spectral floor",
            "Lower limit relative to the noise (power subtraction only).",
        ),
        "denoise.release_ms" => (
            "Release",
            "How fast the reduction returns after speech. Longer = calmer, but more smeared.",
        ),
        "denoise.freq_smooth_oct" => (
            "Frequency smoothing",
            "Smooths the gain across frequency; reduces musical noise, makes the reduction coarser.",
        ),
        "denoise.fft_size" => (
            "FFT size",
            "auto ≈ 43 ms. Larger = finer frequency resolution, but blurred transients.",
        ),
        "denoise.stereo_link" => (
            "Stereo linked",
            "Same gain for both channels; keeps the stereo image.",
        ),
        "denoise.profile.min_duration_s" => (
            "Profile: min. duration",
            "Minimum amount of pause material an automatic profile needs.",
        ),
        "denoise.profile.target_duration_s" => (
            "Profile: target duration",
            "From this amount of pause material on, the profile is fully trusted (≥ min. duration).",
        ),
        "denoise.profile.statistic" => (
            "Profile: averaging",
            "How the pauses are averaged into the profile.",
        ),
        "denoise.profile.min_confidence" => (
            "Profile: min. confidence",
            "Below this, minimum statistics replace the profile.",
        ),
        "knock.enabled" => (
            "Detect handling noise",
            "Detects handling noise and knocks; they are then not boosted by the leveler.",
        ),
        "knock.reduction_db" => (
            "Low-end reduction",
            "Quieter knocks; simultaneous speech briefly sounds thinner there. 0 = detect only.",
        ),
        "knock.max_speech_to_low_db" => (
            "Detection threshold",
            "Speech band this far below the lows ⇒ noise. Higher detects more, but risks deep speech sounds.",
        ),
        "leveler.enabled" => (
            "Leveler on",
            "Evens out speakers and phrases of different loudness.",
        ),
        "leveler.strength" => (
            "Strength",
            "100 % = speakers equally loud, 0 % = differences remain. Above 100 % overcorrects: quiet passages end up slightly above loud ones, which compensates more for the leveler's smoothing and large distance changes. Higher sounds more even, but less lively.",
        ),
        "leveler.max_boost_db" => ("Max. boost", "Largest boost of quiet phrases."),
        "leveler.max_cut_db" => ("Max. cut", "Largest cut of loud phrases."),
        "leveler.pause_max_boost_db" => (
            "Max. gain in pauses",
            "Upper limit of the gain in long pauses; 0 = pauses are not raised.",
        ),
        "leveler.slew_db_per_s" => (
            "Max. change within phrases",
            "How fast the gain may change within a phrase. Higher = faster, but risk of pumping.",
        ),
        "gate.enabled" => (
            "Lower pauses",
            "Off = natural room tone stays. On = pauses nearly silent; may “breathe” at pause edges.",
        ),
        "gate.floor_dbfs" => (
            "Pause level",
            "Target level of pauses in the finished file.",
        ),
        "gate.max_attenuation_db" => (
            "Max. attenuation",
            "At most this much additional attenuation.",
        ),
        "gate.min_pause_ms" => (
            "Min. pause",
            "Shorter pauses stay untouched (otherwise speech gets chopped between words).",
        ),
        "gate.hold_ms" => (
            "Hold",
            "Hold after the last sound before fading out. Longer protects decays.",
        ),
        "gate.fade_out_ms" => (
            "Fade out",
            "Fade into the pause. Longer = smoother, but quiet later.",
        ),
        "gate.fade_in_ms" => ("Fade in", "Fade in before the next word."),
        "gate.pre_open_ms" => (
            "Pre-open",
            "The attenuation is fully lifted this much before speech starts.",
        ),
        "compressor.enabled" => (
            "Compressor on",
            "Catches short loud passages (laughter, exclamations) before the limiter clamps hard.",
        ),
        "compressor.amount" => (
            "Strength",
            "40 % ≈ 1.5:1 (natural), 60 % ≈ 2:1 (punchy). Higher = denser, too high sounds squashed.",
        ),
        "compressor.threshold_above_ref_db" => (
            "Threshold above speech",
            "Threshold relative to the file's speech level. Lower also catches normal syllables.",
        ),
        "compressor.attack_ms" => ("Attack", "How fast the compressor grabs."),
        "compressor.release_ms" => (
            "Release",
            "How fast it lets go again. Shorter = livelier, but risk of pumping.",
        ),
        "deesser.enabled" => (
            "De-esser on",
            "Tames harsh sibilants (S, Sh, Z) without touching the rest of the voice.",
        ),
        "deesser.frequency_hz" => (
            "Frequency",
            "Center of the sibilance band. Male voices more like 5–6 kHz, female voices 7–8 kHz.",
        ),
        "deesser.threshold_db" => (
            "Threshold",
            "Band level relative to the overall level above which it is reduced. Lower = acts earlier and more often.",
        ),
        "deesser.max_reduction_db" => (
            "Maximum reduction",
            "Upper limit of the reduction in the band. 4–8 dB sounds natural, more quickly causes a lisp.",
        ),
        "loudness.enabled" => (
            "Normalize",
            "Brings the integrated loudness (EBU R128) to the target.",
        ),
        "loudness.target_lufs" => (
            "Target loudness",
            "Overall loudness. Platforms usually normalize to −14 to −16 LUFS.",
        ),
        "loudness.measure" => (
            "Measurement",
            "What is brought to the target. Dialog ignores music, noise and pauses; RMS matches ACX/Audible.",
        ),
        "loudness.target_rms_dbfs" => (
            "Target RMS",
            "Only with measurement “RMS”. ACX/Audible requires −23 to −18 dBFS; −20 is the middle.",
        ),
        "loudness.dual_mono" => (
            "Dual mono",
            "Measure mono files as if played from two speakers: the target then applies to stereo playback (mono measurement 3 LU quieter).",
        ),
        "loudness.mode" => (
            "Mode",
            "Album only for episodes of one production; otherwise quiet files stay quiet.",
        ),
        "limiter.enabled" => ("Limiter on", "True-peak limiter with oversampling."),
        "limiter.ceiling_dbtp" => (
            "Ceiling",
            "Upper limit for peaks. Higher relieves the limiter, but risks distortion after MP3/AAC.",
        ),
        "limiter.ceiling_auto" => (
            "Automatic ceiling",
            "Chooses the ceiling by output format: lossless −1 dBTP, MP3/AAC/Opus from 128 kbit/s −1.5, below that −2. Replaces the fixed ceiling.",
        ),
        "limiter.lookahead_ms" => ("Lookahead", "How far ahead the limiter looks."),
        "limiter.release_ms" => ("Release", "How fast the limiter lets go again."),
        "limiter.oversampling" => (
            "Oversampling",
            "Accuracy of peak detection between samples.",
        ),
        "output.format" => (
            "File format",
            "WAV and FLAC are lossless, MP3, AAC and Opus are smaller. AAC needs an installed ffmpeg.",
        ),
        "output.bitrate_kbps" => (
            "Bitrate (kbit/s)",
            "For MP3, AAC and Opus only. Higher = better quality, larger file.",
        ),
        "output.mono" => (
            "Mix down to mono",
            "Mixes stereo to mono before processing; the loudness target applies to the mono file.",
        ),
        "output.bit_depth" => ("Bit depth", "“same as input” turns 32-bit int into 24 bit."),
        "output.dither" => ("Dither", "TPDF dither when reducing the bit depth."),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiu_audio_leveler_pipeline::{PARAM_GROUPS, PARAMS, PRESET_NAMES, ParamKind, Pass};

    #[test]
    fn every_text_has_english() {
        for p in PARAMS {
            assert!(param_en(p.key).is_some(), "Parameter {}", p.key);
            if let ParamKind::Choice(opts) = p.kind {
                for (_, l) in opts {
                    assert!(choice_en(l).is_some(), "Auswahl {l}");
                }
            }
        }
        for g in PARAM_GROUPS {
            assert!(group_en(g).is_some(), "Gruppe {g}");
        }
        for n in PRESET_NAMES {
            assert!(!preset_en(n).is_empty(), "Preset {n}");
        }
        for p in [Pass::Ai, Pass::Analyze, Pass::Measure, Pass::Render] {
            assert_ne!(Lang::En.pass(p.label()), p.label());
        }
    }
}
