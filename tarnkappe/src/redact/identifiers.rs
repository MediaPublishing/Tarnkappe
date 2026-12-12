//! Only the current permanent review. No model, saved vocabulary or vault entries.
use regex::Regex;
use std::{collections::HashMap, sync::LazyLock};

// Horizontal space only. The label and the identifier must share a line.
static LABEL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)\b(ticket|kunden?|personal|fall|vorgang(?:s)?|aktenzeichen)",
        r"(?:[-\p{Zs}\t]?(?:nummer|nr\.?|id))?",
        r"(?:[\p{Zs}\t]*[:=#][\p{Zs}\t]*|[\p{Zs}\t]+)",
    ))
    .unwrap()
});
static VALUE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b[A-Za-z0-9]+(?:[-_/][A-Za-z0-9]+)*\b").unwrap());

fn plausible(value: &str) -> bool {
    if !(4..=48).contains(&value.len()) || value.bytes().filter(u8::is_ascii_digit).count() < 2 {
        return false;
    }
    if value.bytes().any(|c| c.is_ascii_alphabetic()) {
        return true;
    }
    // Plain year, date and fraction lookalikes are too ambiguous.
    value.len() >= 5 && value.bytes().all(|b| b.is_ascii_digit())
}

fn standalone(text: &str, start: usize, end: usize) -> bool {
    let left = &text[..start];
    let right = &text[end..];
    !left.ends_with(['@', '-', '/', '.'])
        && !right.starts_with(['@', '-', '/'])
        && !right
            .strip_prefix('.')
            .is_some_and(|s| s.starts_with(char::is_alphanumeric))
}

pub(super) fn hits(text: &str, exceptions: &[String]) -> Vec<(usize, usize, &'static str, bool)> {
    let mut known = HashMap::new();
    for label in LABEL.captures_iter(text) {
        let start = label.get(0).unwrap().end();
        let Some(m) = VALUE.find_at(text, start) else {
            continue;
        };
        if m.start() != start || !plausible(m.as_str()) || !standalone(text, start, m.end()) {
            continue;
        }
        let key = m.as_str().to_ascii_lowercase();
        if exceptions
            .iter()
            .any(|e| key.eq_ignore_ascii_case(e.trim()))
        {
            continue;
        }
        let kind = match label[1].to_lowercase().as_str() {
            "ticket" => "Ticketnummer",
            "kunde" | "kunden" => "Kundennummer",
            "personal" => "Personalnummer",
            "fall" => "Fallnummer",
            "aktenzeichen" => "Aktenzeichen",
            _ => "Vorgangsnummer",
        };
        known.entry(key).or_insert(kind);
    }
    if known.is_empty() {
        return vec![];
    }
    // One scan for all repetitions, including those before the first label.
    VALUE
        .find_iter(text)
        .filter_map(|m| {
            let kind = *known.get(&m.as_str().to_ascii_lowercase())?;
            standalone(text, m.start(), m.end()).then_some((m.start(), m.end(), kind, false))
        })
        .collect()
}
