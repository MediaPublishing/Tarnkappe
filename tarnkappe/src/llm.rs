//! Optionale lokale KI (Ollama oder LM Studio auf diesem Mac).
//!
//! Tarnkappe spricht dafür ausschließlich mit 127.0.0.1: Der Text verlässt den Mac nicht.
//! Die KI ergänzt nur, was die festen Regeln übersehen (z. B. Namen mitten im Satz, Firmen).
//! Jeder Fund muss wörtlich im Text stehen, sonst wird er verworfen.

use crate::detect::Kind;
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Provider {
    Ollama,
    LmStudio,
}

impl Provider {
    pub fn name(self) -> &'static str {
        match self {
            Provider::Ollama => "Ollama",
            Provider::LmStudio => "LM Studio",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Server {
    pub provider: Provider,
    pub port: u16,
    pub models: Vec<String>,
}

/// Standard-Ports der bekannten lokalen KI-Programme.
pub const DEFAULT_PORTS: [(Provider, u16); 2] = [(Provider::Ollama, 11434), (Provider::LmStudio, 1234)];

/// Nur Verbindungen zu diesem Mac (Loopback) sind erlaubt.
fn http(port: u16, method: &str, path: &str, body: Option<&str>, timeout: Duration) -> Result<(u16, String), String> {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_millis(400)).map_err(|e| e.to_string())?;
    s.set_read_timeout(Some(timeout)).ok();
    s.set_write_timeout(Some(Duration::from_secs(5))).ok();
    let body = body.unwrap_or("");
    let req = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nUser-Agent: Tarnkappe\r\nAccept: application/json\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    s.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    let mut raw = Vec::new();
    s.read_to_end(&mut raw).map_err(|e| e.to_string())?;
    let split = raw.windows(4).position(|w| w == b"\r\n\r\n").ok_or("ungültige Antwort")?;
    let head = String::from_utf8_lossy(&raw[..split]).to_string();
    let mut data = raw[split + 4..].to_vec();
    let status = head.split_whitespace().nth(1).and_then(|c| c.parse::<u16>().ok()).unwrap_or(0);
    if head.to_ascii_lowercase().contains("transfer-encoding: chunked") {
        data = dechunk(&data);
    }
    Ok((status, String::from_utf8_lossy(&data).to_string()))
}

fn dechunk(mut d: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    loop {
        let Some(nl) = d.windows(2).position(|w| w == b"\r\n") else { break };
        let size_str = String::from_utf8_lossy(&d[..nl]);
        let size = usize::from_str_radix(size_str.split(';').next().unwrap_or("0").trim(), 16).unwrap_or(0);
        d = &d[nl + 2..];
        if size == 0 || d.len() < size {
            out.extend_from_slice(&d[..size.min(d.len())]);
            break;
        }
        out.extend_from_slice(&d[..size]);
        d = d.get(size + 2..).unwrap_or(&[]);
    }
    out
}

fn usable(model: &str) -> bool {
    let m = model.to_lowercase();
    !(m.contains("embed") || m.contains("bge-") || m.contains("rerank") || m.contains("whisper") || m.contains("clip"))
}

/// Sucht lokale KI-Programme auf den Standard-Ports.
pub fn discover() -> Vec<Server> {
    DEFAULT_PORTS.iter().filter_map(|(p, port)| probe(*p, *port)).collect()
}

pub fn probe(provider: Provider, port: u16) -> Option<Server> {
    let t = Duration::from_millis(1500);
    let models: Vec<String> = match provider {
        Provider::Ollama => {
            let (st, body) = http(port, "GET", "/api/tags", None, t).ok()?;
            if st != 200 {
                return None;
            }
            let v: serde_json::Value = serde_json::from_str(&body).ok()?;
            v.get("models")?.as_array()?.iter().filter_map(|m| m.get("name").and_then(|n| n.as_str()).map(String::from)).collect()
        }
        Provider::LmStudio => {
            let (st, body) = http(port, "GET", "/v1/models", None, t).ok()?;
            if st != 200 {
                return None;
            }
            let v: serde_json::Value = serde_json::from_str(&body).ok()?;
            v.get("data")?.as_array()?.iter().filter_map(|m| m.get("id").and_then(|n| n.as_str()).map(String::from)).collect()
        }
    };
    Some(Server { provider, port, models: models.into_iter().filter(|m| usable(m)).collect() })
}

/// Bevorzugt kleine, schnelle Instruct-Modelle.
pub fn pick_model(models: &[String], wanted: &str) -> Option<String> {
    if !wanted.is_empty() && models.iter().any(|m| m == wanted) {
        return Some(wanted.to_string());
    }
    const PREF: [&str; 10] = ["qwen3", "qwen2.5", "llama3.2", "gemma3", "llama3.1", "gemma2", "mistral", "phi4", "phi3", "llama3"];
    for p in PREF {
        if let Some(m) = models.iter().find(|m| m.to_lowercase().contains(p)) {
            return Some(m.clone());
        }
    }
    models.first().cloned()
}

const SYSTEM: &str = "Du findest personenbezogene und vertrauliche Angaben in deutschen und englischen Texten. Du antwortest ausschließlich mit JSON.";

fn prompt(text: &str) -> String {
    format!(
        "Finde im Text alle Angaben, die eine Person oder Firma erkennbar machen:\n\
         PERSON: Namen von Menschen, auch einzelne Vor- oder Nachnamen\n\
         FIRMA: Firmen, Kanzleien, Praxen, Vereine, Behörden mit Eigennamen\n\
         ADRESSE: Straße mit Hausnummer\n\
         ORT: Ort mit Postleitzahl\n\
         NUMMER: Kunden-, Vertrags-, Akten-, Rechnungs-, Personal- oder Versichertennummern\n\
         Gib jede Fundstelle exakt so zurück, wie sie im Text steht. Keine allgemeinen Wörter, Berufe, Produkte, Datumsangaben oder Beträge. Platzhalter in eckigen Klammern ignorieren.\n\
         Format: {{\"funde\":[{{\"text\":\"...\",\"typ\":\"PERSON\"}}]}}\n\nText:\n\"\"\"\n{text}\n\"\"\""
    )
}

fn kind_of(typ: &str) -> Kind {
    match typ.trim().to_uppercase().as_str() {
        "PERSON" | "NAME" => Kind::Name,
        "FIRMA" | "ORGANISATION" | "UNTERNEHMEN" => Kind::Company,
        "ADRESSE" | "STRASSE" => Kind::Street,
        "ORT" | "PLZ" => Kind::City,
        _ => Kind::Custom,
    }
}

/// Liest die Funde aus der Antwort und behält nur, was wörtlich im Text vorkommt.
pub fn parse_findings(content: &str, text: &str) -> Vec<(String, Kind)> {
    let start = content.find(['{', '[']).unwrap_or(0);
    let end = content.rfind(['}', ']']).map(|e| e + 1).unwrap_or(content.len());
    let json = content.get(start..end).unwrap_or("");
    let v: serde_json::Value = serde_json::from_str(json).unwrap_or(serde_json::Value::Null);
    let arr = if let Some(a) = v.as_array() {
        a.clone()
    } else if let Some(o) = v.as_object() {
        o.values().find_map(|x| x.as_array().cloned()).unwrap_or_default()
    } else {
        vec![]
    };
    let mut out: Vec<(String, Kind)> = Vec::new();
    for item in arr {
        let (t, typ) = match &item {
            serde_json::Value::String(s) => (s.clone(), String::new()),
            serde_json::Value::Object(o) => (
                o.get("text").or_else(|| o.get("wert")).and_then(|x| x.as_str()).unwrap_or("").to_string(),
                o.get("typ").or_else(|| o.get("type")).and_then(|x| x.as_str()).unwrap_or("").to_string(),
            ),
            _ => continue,
        };
        let t = t.trim().trim_matches(|c: char| c == '"' || c == ',' || c == '.').to_string();
        let words = t.split_whitespace().count();
        let plausible = t.chars().count() >= 3
            && t.chars().count() <= 80
            && words <= 6
            && !t.contains('[')
            && t.chars().any(|c| c.is_uppercase() || c.is_ascii_digit())
            && text.contains(&t);
        if plausible && !out.iter().any(|(x, _)| *x == t) {
            out.push((t, kind_of(&typ)));
        }
    }
    out
}

/// Fragt das lokale Modell nach weiteren Fundstellen. Langer Text wird in Stücken geprüft.
pub fn find(server: &Server, model: &str, text: &str) -> Result<(Vec<(String, Kind)>, Duration), String> {
    let t0 = Instant::now();
    let mut found: Vec<(String, Kind)> = Vec::new();
    for chunk in chunks(text, 2500).into_iter().take(6) {
        let content = ask(server, model, &chunk)?;
        for f in parse_findings(&content, &chunk) {
            if !found.iter().any(|(x, _)| *x == f.0) {
                found.push(f);
            }
        }
    }
    Ok((found, t0.elapsed()))
}

fn ask(server: &Server, model: &str, chunk: &str) -> Result<String, String> {
    let messages = serde_json::json!([
        {"role": "system", "content": SYSTEM},
        {"role": "user", "content": prompt(chunk)}
    ]);
    let timeout = Duration::from_secs(90);
    match server.provider {
        Provider::Ollama => {
            let body = serde_json::json!({
                "model": model, "messages": messages, "stream": false, "format": "json",
                "keep_alive": "15m", "options": {"temperature": 0}
            });
            let (st, resp) = http(server.port, "POST", "/api/chat", Some(&body.to_string()), timeout)?;
            if st != 200 {
                return Err(format!("Ollama antwortet mit {st}"));
            }
            let v: serde_json::Value = serde_json::from_str(&resp).map_err(|e| e.to_string())?;
            Ok(v.pointer("/message/content").and_then(|c| c.as_str()).unwrap_or("").to_string())
        }
        Provider::LmStudio => {
            let body = serde_json::json!({"model": model, "messages": messages, "stream": false, "temperature": 0});
            let (st, resp) = http(server.port, "POST", "/v1/chat/completions", Some(&body.to_string()), timeout)?;
            if st != 200 {
                return Err(format!("LM Studio antwortet mit {st}"));
            }
            let v: serde_json::Value = serde_json::from_str(&resp).map_err(|e| e.to_string())?;
            Ok(v.pointer("/choices/0/message/content").and_then(|c| c.as_str()).unwrap_or("").to_string())
        }
    }
}

/// Teilt an Zeilengrenzen in Stücke von höchstens `max` Bytes.
fn chunks(text: &str, max: usize) -> Vec<String> {
    let mut out = vec![];
    let mut cur = String::new();
    for line in text.split_inclusive('\n') {
        if cur.len() + line.len() > max && !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
        if line.len() > max {
            let mut l = line;
            while l.len() > max {
                let mut cut = max;
                while !l.is_char_boundary(cut) {
                    cut -= 1;
                }
                out.push(l[..cut].to_string());
                l = &l[cut..];
            }
            cur.push_str(l);
        } else {
            cur.push_str(line);
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur);
    }
    out
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::net::TcpListener;

    /// Kleiner Ersatz-Server, der wie Ollama antwortet (nur für Tests).
    pub fn fake_ollama(answer: &'static str) -> u16 {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for stream in l.incoming().flatten() {
                let mut s = stream;
                let mut buf = vec![0u8; 65536];
                let mut req = Vec::new();
                loop {
                    let n = s.read(&mut buf).unwrap_or(0);
                    if n == 0 {
                        break;
                    }
                    req.extend_from_slice(&buf[..n]);
                    if let Some(p) = req.windows(4).position(|w| w == b"\r\n\r\n") {
                        let head = String::from_utf8_lossy(&req[..p]).to_lowercase();
                        let len = head.lines().find_map(|l| l.strip_prefix("content-length:")).and_then(|v| v.trim().parse::<usize>().ok()).unwrap_or(0);
                        if req.len() >= p + 4 + len {
                            break;
                        }
                    }
                }
                let head = String::from_utf8_lossy(&req);
                let body = if head.starts_with("GET /api/tags") {
                    r#"{"models":[{"name":"nomic-embed-text:latest"},{"name":"llama3.2:3b"}]}"#.to_string()
                } else {
                    serde_json::json!({"message": {"role": "assistant", "content": answer}}).to_string()
                };
                // absichtlich „chunked“, wie es Ollama tun kann
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nTransfer-Encoding: chunked\r\n\r\n{:x}\r\n{}\r\n0\r\n\r\n",
                    body.len(),
                    body
                );
                let _ = s.write_all(resp.as_bytes());
            }
        });
        port
    }

    #[test]
    fn discovers_and_finds_with_fake_ollama() {
        let port = fake_ollama(r#"{"funde":[{"text":"Herr Brandl","typ":"PERSON"},{"text":"Brandl","typ":"PERSON"},{"text":"Kanzlei Hofer & Partner","typ":"FIRMA"},{"text":"Erfunden GmbH","typ":"FIRMA"},{"text":"KD-55821","typ":"NUMMER"},{"text":"heute","typ":"PERSON"}]}"#);
        let srv = probe(Provider::Ollama, port).expect("Ersatz-Ollama gefunden");
        assert_eq!(srv.models, vec!["llama3.2:3b".to_string()], "Embedding-Modell aussortiert");
        assert_eq!(pick_model(&srv.models, ""), Some("llama3.2:3b".into()));
        let text = "Wie besprochen hat Brandl die Unterlagen an die Kanzlei Hofer & Partner geschickt, Kundennummer KD-55821. Bitte heute erledigen.";
        let (found, _) = find(&srv, "llama3.2:3b", text).unwrap();
        let texts: Vec<&str> = found.iter().map(|(t, _)| t.as_str()).collect();
        assert!(texts.contains(&"Brandl") && texts.contains(&"Kanzlei Hofer & Partner") && texts.contains(&"KD-55821"), "{texts:?}");
        assert!(!texts.contains(&"Erfunden GmbH"), "nicht im Text → verworfen");
        assert!(!texts.contains(&"heute"), "klein geschrieben → verworfen");
        assert!(!texts.contains(&"Herr Brandl"));
    }

    #[test]
    fn chunking_keeps_all_text() {
        let t = "Zeile mit Text\n".repeat(500);
        let c = chunks(&t, 2500);
        assert!(c.len() > 1 && c.iter().all(|x| x.len() <= 2500));
        assert_eq!(c.concat(), t);
    }
}
