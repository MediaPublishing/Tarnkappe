//! Tresor: Zuordnung Platzhalter ↔ Originalwert. Bleibt nur im Arbeitsspeicher.

use crate::detect::{self, DetectOptions, Kind, Span};
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;
use std::time::{Duration, SystemTime};

#[derive(Clone, Debug)]
pub struct Entry {
    pub token: String,
    pub original: String,
    pub kind: Kind,
    pub last_used: SystemTime,
    pub uses: u32,
}

#[derive(Default, Clone)]
pub struct Vault {
    entries: Vec<Entry>,
    by_key: HashMap<String, usize>,
    by_token: HashMap<String, usize>,
    counters: HashMap<Kind, usize>,
}

#[derive(Clone, Debug)]
pub struct Replacement {
    pub start: usize,
    pub end: usize,
    pub text: String,
    pub kind: Kind,
}

pub struct MaskOutcome {
    pub text: String,
    pub reps: Vec<Replacement>,
}

impl MaskOutcome {
    pub fn kinds_summary(&self) -> String {
        let mut counts: Vec<(Kind, usize)> = Vec::new();
        for r in &self.reps {
            if let Some(x) = counts.iter_mut().find(|(k, _)| *k == r.kind) {
                x.1 += 1;
            } else {
                counts.push((r.kind, 1));
            }
        }
        counts.sort();
        counts.iter().map(|(k, n)| format!("{n}× {}", k.short())).collect::<Vec<_>>().join(", ")
    }
}

fn norm_key(kind: Kind, s: &str) -> String {
    let base = match kind {
        Kind::Email | Kind::Url => s.trim().to_lowercase(),
        Kind::Phone | Kind::Iban | Kind::Card | Kind::SocialId | Kind::TaxId => s.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_uppercase(),
        _ => s.split_whitespace().collect::<Vec<_>>().join(" "),
    };
    format!("{:?}:{}", kind, base)
}

pub fn token_regex() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| {
        Regex::new(r"\\?\[\s*([A-Za-zÄÖÜäöü]+(?:\\?_[A-Za-zÄÖÜäöü]+)*\\?_\d+(?:\\?_[A-Za-zÄÖÜäöü]+)?)\s*\\?\]").unwrap()
    })
}

fn token_key(raw: &str) -> String {
    format!("[{}]", raw.replace('\\', "").to_uppercase())
}

pub struct Settings<'a> {
    pub enabled: &'a HashSet<Kind>,
    pub custom_terms: &'a [String],
    pub allow_terms: &'a [String],
    /// Zusätzliche Funde der lokalen KI
    pub extra: &'a [(String, Kind)],
    /// Früher anonymisierte Werte wiederfinden (aus bei "nur bestimmte Begriffe")
    pub use_known: bool,
}

impl Vault {
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn clear(&mut self) {
        // Alte Chatantworten dürfen nicht auf neue Personen verweisen.
        self.entries.clear();
        self.reindex();
    }

    pub fn remove(&mut self, token: &str) {
        self.entries.retain(|e| e.token != token);
        self.reindex();
    }

    pub fn expire(&mut self, max_age: Duration) -> usize {
        let now = SystemTime::now();
        let before = self.entries.len();
        self.entries.retain(|e| now.duration_since(e.last_used).unwrap_or_default() < max_age);
        let removed = before - self.entries.len();
        if removed > 0 {
            self.reindex();
        }
        removed
    }

    fn reindex(&mut self) {
        self.by_key.clear();
        self.by_token.clear();
        for (i, e) in self.entries.iter().enumerate() {
            self.by_key.insert(norm_key(e.kind, &e.original), i);
            self.by_token.insert(e.token.clone(), i);
        }
    }

    fn known_values(&self) -> Vec<(String, Kind)> {
        self.entries.iter().map(|e| (e.original.clone(), e.kind)).collect()
    }

    fn token_for(&mut self, kind: Kind, original: &str) -> String {
        let key = norm_key(kind, original);
        let now = SystemTime::now();
        if let Some(&i) = self.by_key.get(&key) {
            let e = &mut self.entries[i];
            e.uses += 1;
            e.last_used = now;
            return e.token.clone();
        }
        let n = self.counters.entry(kind).or_insert(0);
        *n += 1;
        let token = format!("[{}_{}]", kind.token_label(), n);
        self.insert(token.clone(), original, kind, now);
        token
    }

    fn insert(&mut self, token: String, original: &str, kind: Kind, now: SystemTime) {
        let key = norm_key(kind, original);
        let idx = self.entries.len();
        self.entries.push(Entry { token: token.clone(), original: original.to_string(), kind, last_used: now, uses: 1 });
        self.by_key.insert(key, idx);
        self.by_token.insert(token, idx);
    }

    /// Nur erkennen, nichts speichern (für die Vorschau).
    pub fn analyze(&self, text: &str, s: &Settings) -> Vec<Span> {
        let mut known = if s.use_known { self.known_values() } else { Vec::new() };
        known.extend(s.extra.iter().cloned());
        let opt = DetectOptions { enabled: s.enabled, custom_terms: s.custom_terms, allow_terms: s.allow_terms, known: &known };
        // bereits vorhandene Platzhalter nie anfassen
        let tokens: Vec<(usize, usize)> = token_regex().find_iter(text).map(|m| (m.start(), m.end())).collect();
        let spans = detect::detect(text, &opt);
        let spans = detect::merge_adjacent_names(text, spans);
        spans.into_iter().filter(|sp| !tokens.iter().any(|(a, b)| sp.start < *b && *a < sp.end)).collect()
    }

    /// Ersetzungen für den Text berechnen und im Tresor merken.
    pub fn mask_replacements(&mut self, text: &str, s: &Settings) -> Vec<Replacement> {
        let spans = self.analyze(text, s);
        let mut reps = Vec::new();
        for sp in spans {
            let original = &text[sp.start..sp.end];
            let token = self.token_for(sp.kind, original);
            // Bei vollen Namen auch die Einzelteile merken (Vorname/Nachname)
            if sp.kind == Kind::Name {
                let parts: Vec<&str> = original.split_whitespace().collect();
                if parts.len() >= 2 {
                    let base = token.trim_end_matches(']').to_string();
                    let first = parts[0];
                    let last = parts[parts.len() - 1];
                    for (part, suffix) in [(first, "VORNAME"), (last, "NACHNAME")] {
                        if part.chars().count() >= 3 && !self.by_key.contains_key(&norm_key(Kind::Name, part)) {
                            let t = format!("{base}_{suffix}]");
                            if !self.by_token.contains_key(&t) {
                                self.insert(t, part, Kind::Name, SystemTime::now());
                            }
                        }
                    }
                }
            }
            reps.push(Replacement { start: sp.start, end: sp.end, text: token, kind: sp.kind });
        }
        reps
    }

    pub fn mask(&mut self, text: &str, s: &Settings) -> MaskOutcome {
        let reps = self.mask_replacements(text, s);
        MaskOutcome { text: apply(text, &reps), reps }
    }

    pub fn has_tokens(&self, text: &str) -> bool {
        token_regex()
            .captures_iter(text)
            .any(|c| self.by_token.contains_key(&token_key(c.get(1).unwrap().as_str())))
    }

    /// Platzhalter → Originalwerte
    pub fn restore_replacements(&self, text: &str) -> Vec<Replacement> {
        let mut reps = Vec::new();
        for cap in token_regex().captures_iter(text) {
            let m = cap.get(0).unwrap();
            let key = token_key(cap.get(1).unwrap().as_str());
            if let Some(&i) = self.by_token.get(&key) {
                let e = &self.entries[i];
                reps.push(Replacement { start: m.start(), end: m.end(), text: e.original.clone(), kind: e.kind });
            }
        }
        reps
    }

    pub fn restore(&self, text: &str) -> (String, usize) {
        let reps = self.restore_replacements(text);
        (apply(text, &reps), reps.len())
    }

    /// Unbekannte Platzhalter (z. B. nach App-Neustart)
    pub fn unknown_tokens(&self, text: &str) -> Vec<String> {
        token_regex()
            .captures_iter(text)
            .map(|c| token_key(c.get(1).unwrap().as_str()))
            .filter(|k| !self.by_token.contains_key(k))
            .collect()
    }

    pub fn touch_restored(&mut self, text: &str) {
        let now = SystemTime::now();
        let idx: Vec<usize> = token_regex()
            .captures_iter(text)
            .filter_map(|c| self.by_token.get(&token_key(c.get(1).unwrap().as_str())).copied())
            .collect();
        for i in idx {
            self.entries[i].last_used = now;
        }
    }
}

pub fn apply(text: &str, reps: &[Replacement]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut pos = 0;
    for r in reps {
        if r.start < pos {
            continue;
        }
        out.push_str(&text[pos..r.start]);
        out.push_str(&r.text);
        pos = r.end;
    }
    out.push_str(&text[pos..]);
    out
}

/// Text für RTF escapen (Nicht-ASCII → \uN?)
pub fn rtf_escape(s: &str) -> String {
    let mut o = String::new();
    for ch in s.chars() {
        match ch {
            '\\' => o.push_str("\\\\"),
            '{' => o.push_str("\\{"),
            '}' => o.push_str("\\}"),
            c if (c as u32) < 128 => o.push(c),
            c => {
                let mut buf = [0u16; 2];
                for u in c.encode_utf16(&mut buf) {
                    o.push_str(&format!("\\u{}?", *u as i16));
                }
            }
        }
    }
    o
}

pub fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// Hilfsfunktion für die Anzeige: Originalwert teilweise verdecken
pub fn obscure(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= 2 {
        return "••".into();
    }
    let keep = 1.max(chars.len() / 6);
    let mut o: String = chars[..keep].iter().collect();
    o.push_str(&"•".repeat((chars.len() - keep * 2).min(10)));
    o.extend(&chars[chars.len() - keep..]);
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detect::Kind;

    fn settings() -> (HashSet<Kind>, Vec<String>, Vec<String>) {
        (Kind::ALL.iter().copied().filter(|k| k.default_on()).collect(), vec![], vec![])
    }

    #[test]
    fn clear_never_reassigns_old_tokens() {
        let mut v = Vault::default();
        let first = v.token_for(Kind::Name, "Anna");
        v.clear();
        let second = v.token_for(Kind::Name, "Tim");
        assert_ne!(first, second);
        assert_eq!(v.restore(&first).1, 0);
    }

    #[test]
    fn sample_roundtrip() {
        let (k, c, a) = settings();
        let s = Settings { enabled: &k, custom_terms: &c, allow_terms: &a, extra: &[], use_known: true };
        let mut v = Vault::default();
        let text = crate::ui::SAMPLE;
        let m = v.mask(text, &s);
        println!("{}\n---", m.text);
        for e in v.entries() {
            println!("{} = {}", e.token, e.original);
        }
        for needle in ["Anna Schneider", "anna.schneider@beispiel.de", "Thomas", "Hauptstraße 12", "10115 Berlin", "0171 2345678", "DE89 3704 0044 0532 0130 00"] {
            assert!(!m.text.contains(needle), "nicht anonymisiert: {needle}");
        }
        let answer = "Liebe [NAME_1]\n\nDanke! Ich melde mich unter [TELEFON_1] bzw. \\[EMAIL\\_1\\]. Grüsse an [NAME_1_VORNAME].";
        let (r, n) = v.restore(answer);
        println!("{r}");
        assert_eq!(n, 4);
        assert!(r.contains("Anna Schneider") && r.contains("0171 2345678") && r.contains("anna.schneider@beispiel.de") && r.contains("an Anna."));
    }

    #[test]
    fn more_cases() {
        let (k, c, a) = settings();
        let custom = vec!["Projekt Phoenix".to_string()];
        let s = Settings { enabled: &k, custom_terms: &custom, allow_terms: &a, extra: &[], use_known: true };
        let _ = c;
        let mut v = Vault::default();
        let text = "Sehr geehrter Herr Müller\n\nAm 01.12.2026 um 14:00 treffen wir uns. Projekt Phoenix ist vertraulich.\nTel: 044 123 45 67, AHV 756.1234.5678.97, geb. 12.03.1985\nKarte 4111 1111 1111 1111, Server 192.168.1.20\nIm Jahr 2026 Umsatz steigern.\n\nMit freundlichen Grüssen\nPeter Meier\nMusterweg 5\n3000 Bern";
        let m = v.mask(text, &s);
        println!("{}", m.text);
        for needle in ["Müller", "Projekt Phoenix", "044 123 45 67", "756.1234.5678.97", "12.03.1985", "4111 1111 1111 1111", "192.168.1.20", "Peter Meier", "Musterweg 5", "3000 Bern"] {
            assert!(!m.text.contains(needle), "nicht anonymisiert: {needle}");
        }
        for keep in ["01.12.2026", "14:00", "Im Jahr 2026 Umsatz"] {
            assert!(m.text.contains(keep), "fälschlich anonymisiert: {keep}");
        }
    }
}

#[cfg(test)]
mod table_tests {
    use super::*;
    use crate::detect::Kind;

    /// Liste/Tabelle mit erfundenen Namen (wie aus einer Web-Tabelle kopiert)
    pub const TABLE: &str = "Person\tZugangsende\nTimo Wehrli\t01.12.2026\nMichael Kramer\t01.12.2026\nTino Rabe\t01.12.2026\nKathrin Schilt\t02.12.2026\nSteffen Szabo\t02.12.2026\nThierry Eiberg\t02.12.2026\nMichael Heinzer\t15.03.2027\nCatalina Bardow\t02.04.2027\nFrank Blume\t27.04.2027\nMatthias Hofer\t30.04.2027";

    #[test]
    fn table_of_people() {
        let k: HashSet<Kind> = Kind::ALL.iter().copied().filter(|k| k.default_on()).collect();
        let (c, a) = (vec![], vec![]);
        let s = Settings { enabled: &k, custom_terms: &c, allow_terms: &a, extra: &[], use_known: true };
        let mut v = Vault::default();
        let m = v.mask(TABLE, &s);
        println!("{}", m.text);
        for row in TABLE.lines().skip(1) {
            let name = row.split('\t').next().unwrap();
            assert!(!m.text.contains(name), "nicht anonymisiert: {name}");
        }
        assert!(m.text.starts_with("Person\tZugangsende"));
        assert!(m.text.contains("01.12.2026"));
        // Fliesstext mit Name am Satzanfang
        let t = "Jens Mönch ebenfalls prüfen ob es da in Fluent oder sonstwo eine Kommunikation gibt, sonst auf Skool entfernen\n\nDiese hier auch entfernen/revoken\n\nTimo Wehrli 01.12.2026\nSteffen Szabo 02.12.2026";
        let m2 = v.mask(t, &s);
        println!("{}", m2.text);
        for n in ["Jens Mönch", "Timo Wehrli", "Steffen Szabo"] {
            assert!(!m2.text.contains(n), "nicht anonymisiert: {n}");
        }
        for keep in ["Fluent", "Skool", "Diese hier auch entfernen/revoken", "Kommunikation"] {
            assert!(m2.text.contains(keep), "fälschlich anonymisiert: {keep}");
        }
        // Gewöhnliche Aufzählungen bleiben stehen
        let plain = "Offene Punkte\nNeue Kunden\nGute Nachrichten\n\nStatus\tWert\nNeue Version\t3\nAlte Version\t2";
        let m3 = v.mask(plain, &s);
        assert_eq!(m3.text, plain, "Aufzählung fälschlich anonymisiert: {}", m3.text);
    }
}

#[cfg(test)]
mod dach_tests {
    use super::*;
    use crate::detect::Kind;

    #[test]
    fn german_ids_and_formats() {
        let k: HashSet<Kind> = Kind::ALL.iter().copied().filter(|k| k.default_on()).collect();
        let (c, a) = (vec![], vec![]);
        let s = Settings { enabled: &k, custom_terms: &c, allow_terms: &a, extra: &[], use_known: true };
        let mut v = Vault::default();
        let text = "Steuer-ID: 86095742719\nSteuernummer: 21/815/08150\nUSt-IdNr. DE123456789\nRentenversicherungsnummer 65 170839 J 003\nKrankenversichertennummer A123456780\nSVNR (AT) 1237 010180\nAHV 756.1234.5678.97\nTel. (030) 1234567, mobil 0171 2345678, +49 30 12345678\nSchillerstraße 5, 80331 München\nBestellt am 01.12.2026, Auftrag 4711, 3 Stück.";
        let m = v.mask(text, &s);
        println!("{}", m.text);
        for n in ["86095742719", "21/815/08150", "DE123456789", "65 170839 J 003", "A123456780", "1237 010180", "756.1234.5678.97", "(030) 1234567", "0171 2345678", "+49 30 12345678", "Schillerstraße 5", "80331 München"] {
            assert!(!m.text.contains(n), "nicht anonymisiert: {n}");
        }
        for keep in ["01.12.2026", "Auftrag 4711", "3 Stück"] {
            assert!(m.text.contains(keep), "fälschlich anonymisiert: {keep}");
        }
    }
}
