//! Locale tables extracted from Unicode CLDR 48.0.0. See notices/CLDR.txt.
use serde_json::Value;
use std::sync::OnceLock;
/// Match a canonical locale using language and region fallback.
pub fn lookup(locale: &str) -> Option<&'static str> {
    let mut base = locale;
    if base.starts_with("zh-TW") || base.starts_with("zh-HK") || base.starts_with("zh-MO") {
        return Some("zh-Hant");
    }
    loop {
        match base {
            "ar" => return Some("ar"),
            "bn" => return Some("bn"),
            "cs" => return Some("cs"),
            "da" => return Some("da"),
            "de" => return Some("de"),
            "el" => return Some("el"),
            "en" => return Some("en"),
            "en-AU" => return Some("en-AU"),
            "en-CA" => return Some("en-CA"),
            "en-GB" => return Some("en-GB"),
            "en-IN" => return Some("en-IN"),
            "es" => return Some("es"),
            "es-MX" => return Some("es-MX"),
            "fa" => return Some("fa"),
            "fi" => return Some("fi"),
            "fil" => return Some("fil"),
            "fr" => return Some("fr"),
            "fr-CA" => return Some("fr-CA"),
            "gu" => return Some("gu"),
            "he" => return Some("he"),
            "hi" => return Some("hi"),
            "hu" => return Some("hu"),
            "id" => return Some("id"),
            "it" => return Some("it"),
            "ja" => return Some("ja"),
            "kn" => return Some("kn"),
            "ko" => return Some("ko"),
            "ml" => return Some("ml"),
            "mr" => return Some("mr"),
            "nl" => return Some("nl"),
            "pa" => return Some("pa"),
            "pl" => return Some("pl"),
            "pt" => return Some("pt"),
            "pt-PT" => return Some("pt-PT"),
            "ro" => return Some("ro"),
            "ru" => return Some("ru"),
            "sv" => return Some("sv"),
            "sw" => return Some("sw"),
            "ta" => return Some("ta"),
            "te" => return Some("te"),
            "th" => return Some("th"),
            "tr" => return Some("tr"),
            "uk" => return Some("uk"),
            "ur" => return Some("ur"),
            "vi" => return Some("vi"),
            "zh" => return Some("zh"),
            "zh-Hant" => return Some("zh-Hant"),
            _ => base = base.rsplit_once('-')?.0,
        }
    }
}
fn load(cell: &'static OnceLock<Value>, data: &str) -> &'static Value {
    cell.get_or_init(|| serde_json::from_str(data).expect("validated CLDR table"))
}
/// Load the selected, immutable locale data once per process.
pub fn data(locale: &str) -> &'static Value {
    match lookup(locale).unwrap_or("en") {
        "ar" => {
            static DATA: OnceLock<Value> = OnceLock::new();
            load(&DATA, include_str!("ar.json"))
        }
        "bn" => {
            static DATA: OnceLock<Value> = OnceLock::new();
            load(&DATA, include_str!("bn.json"))
        }
        "cs" => {
            static DATA: OnceLock<Value> = OnceLock::new();
            load(&DATA, include_str!("cs.json"))
        }
        "da" => {
            static DATA: OnceLock<Value> = OnceLock::new();
            load(&DATA, include_str!("da.json"))
        }
        "de" => {
            static DATA: OnceLock<Value> = OnceLock::new();
            load(&DATA, include_str!("de.json"))
        }
        "el" => {
            static DATA: OnceLock<Value> = OnceLock::new();
            load(&DATA, include_str!("el.json"))
        }
        "en" => {
            static DATA: OnceLock<Value> = OnceLock::new();
            load(&DATA, include_str!("en.json"))
        }
        "en-AU" => {
            static DATA: OnceLock<Value> = OnceLock::new();
            load(&DATA, include_str!("en-AU.json"))
        }
        "en-CA" => {
            static DATA: OnceLock<Value> = OnceLock::new();
            load(&DATA, include_str!("en-CA.json"))
        }
        "en-GB" => {
            static DATA: OnceLock<Value> = OnceLock::new();
            load(&DATA, include_str!("en-GB.json"))
        }
        "en-IN" => {
            static DATA: OnceLock<Value> = OnceLock::new();
            load(&DATA, include_str!("en-IN.json"))
        }
        "es" => {
            static DATA: OnceLock<Value> = OnceLock::new();
            load(&DATA, include_str!("es.json"))
        }
        "es-MX" => {
            static DATA: OnceLock<Value> = OnceLock::new();
            load(&DATA, include_str!("es-MX.json"))
        }
        "fa" => {
            static DATA: OnceLock<Value> = OnceLock::new();
            load(&DATA, include_str!("fa.json"))
        }
        "fi" => {
            static DATA: OnceLock<Value> = OnceLock::new();
            load(&DATA, include_str!("fi.json"))
        }
        "fil" => {
            static DATA: OnceLock<Value> = OnceLock::new();
            load(&DATA, include_str!("fil.json"))
        }
        "fr" => {
            static DATA: OnceLock<Value> = OnceLock::new();
            load(&DATA, include_str!("fr.json"))
        }
        "fr-CA" => {
            static DATA: OnceLock<Value> = OnceLock::new();
            load(&DATA, include_str!("fr-CA.json"))
        }
        "gu" => {
            static DATA: OnceLock<Value> = OnceLock::new();
            load(&DATA, include_str!("gu.json"))
        }
        "he" => {
            static DATA: OnceLock<Value> = OnceLock::new();
            load(&DATA, include_str!("he.json"))
        }
        "hi" => {
            static DATA: OnceLock<Value> = OnceLock::new();
            load(&DATA, include_str!("hi.json"))
        }
        "hu" => {
            static DATA: OnceLock<Value> = OnceLock::new();
            load(&DATA, include_str!("hu.json"))
        }
        "id" => {
            static DATA: OnceLock<Value> = OnceLock::new();
            load(&DATA, include_str!("id.json"))
        }
        "it" => {
            static DATA: OnceLock<Value> = OnceLock::new();
            load(&DATA, include_str!("it.json"))
        }
        "ja" => {
            static DATA: OnceLock<Value> = OnceLock::new();
            load(&DATA, include_str!("ja.json"))
        }
        "kn" => {
            static DATA: OnceLock<Value> = OnceLock::new();
            load(&DATA, include_str!("kn.json"))
        }
        "ko" => {
            static DATA: OnceLock<Value> = OnceLock::new();
            load(&DATA, include_str!("ko.json"))
        }
        "ml" => {
            static DATA: OnceLock<Value> = OnceLock::new();
            load(&DATA, include_str!("ml.json"))
        }
        "mr" => {
            static DATA: OnceLock<Value> = OnceLock::new();
            load(&DATA, include_str!("mr.json"))
        }
        "nl" => {
            static DATA: OnceLock<Value> = OnceLock::new();
            load(&DATA, include_str!("nl.json"))
        }
        "pa" => {
            static DATA: OnceLock<Value> = OnceLock::new();
            load(&DATA, include_str!("pa.json"))
        }
        "pl" => {
            static DATA: OnceLock<Value> = OnceLock::new();
            load(&DATA, include_str!("pl.json"))
        }
        "pt" => {
            static DATA: OnceLock<Value> = OnceLock::new();
            load(&DATA, include_str!("pt.json"))
        }
        "pt-PT" => {
            static DATA: OnceLock<Value> = OnceLock::new();
            load(&DATA, include_str!("pt-PT.json"))
        }
        "ro" => {
            static DATA: OnceLock<Value> = OnceLock::new();
            load(&DATA, include_str!("ro.json"))
        }
        "ru" => {
            static DATA: OnceLock<Value> = OnceLock::new();
            load(&DATA, include_str!("ru.json"))
        }
        "sv" => {
            static DATA: OnceLock<Value> = OnceLock::new();
            load(&DATA, include_str!("sv.json"))
        }
        "sw" => {
            static DATA: OnceLock<Value> = OnceLock::new();
            load(&DATA, include_str!("sw.json"))
        }
        "ta" => {
            static DATA: OnceLock<Value> = OnceLock::new();
            load(&DATA, include_str!("ta.json"))
        }
        "te" => {
            static DATA: OnceLock<Value> = OnceLock::new();
            load(&DATA, include_str!("te.json"))
        }
        "th" => {
            static DATA: OnceLock<Value> = OnceLock::new();
            load(&DATA, include_str!("th.json"))
        }
        "tr" => {
            static DATA: OnceLock<Value> = OnceLock::new();
            load(&DATA, include_str!("tr.json"))
        }
        "uk" => {
            static DATA: OnceLock<Value> = OnceLock::new();
            load(&DATA, include_str!("uk.json"))
        }
        "ur" => {
            static DATA: OnceLock<Value> = OnceLock::new();
            load(&DATA, include_str!("ur.json"))
        }
        "vi" => {
            static DATA: OnceLock<Value> = OnceLock::new();
            load(&DATA, include_str!("vi.json"))
        }
        "zh" => {
            static DATA: OnceLock<Value> = OnceLock::new();
            load(&DATA, include_str!("zh.json"))
        }
        "zh-Hant" => {
            static DATA: OnceLock<Value> = OnceLock::new();
            load(&DATA, include_str!("zh-Hant.json"))
        }
        _ => unreachable!(),
    }
}
pub(super) fn digits(code: &str) -> u8 {
    match code {
        "ADP" => 0,
        "AFN" => 0,
        "ALL" => 0,
        "BHD" => 3,
        "BIF" => 0,
        "BYR" => 0,
        "CLF" => 4,
        "CLP" => 0,
        "COP" => 0,
        "DJF" => 0,
        "ESP" => 0,
        "GNF" => 0,
        "HUF" => 0,
        "IDR" => 0,
        "IQD" => 0,
        "IRR" => 0,
        "ISK" => 0,
        "ITL" => 0,
        "JOD" => 3,
        "JPY" => 0,
        "KMF" => 0,
        "KPW" => 0,
        "KRW" => 0,
        "KWD" => 3,
        "LAK" => 0,
        "LBP" => 0,
        "LUF" => 0,
        "LYD" => 3,
        "MGA" => 0,
        "MGF" => 0,
        "MMK" => 0,
        "MRO" => 0,
        "OMR" => 3,
        "PKR" => 0,
        "PYG" => 0,
        "RSD" => 0,
        "RWF" => 0,
        "SLL" => 0,
        "SOS" => 0,
        "STD" => 0,
        "SYP" => 0,
        "TMM" => 0,
        "TND" => 3,
        "TRL" => 0,
        "UGX" => 0,
        "UYI" => 0,
        "UYW" => 4,
        "VND" => 0,
        "VUV" => 0,
        "XAF" => 0,
        "XOF" => 0,
        "XPF" => 0,
        "YER" => 0,
        "ZMK" => 0,
        "ZWD" => 0,
        _ => 2,
    }
}
