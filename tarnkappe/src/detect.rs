//! Lokale Erkennung persönlicher Daten (ohne Cloud, ohne KI-Modell).
//! Regeln + Plausibilitätsprüfungen (IBAN-Prüfsumme, Luhn, Kontext für Namen).

use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, PartialOrd, Ord)]
pub enum Kind {
    Name,
    Email,
    Phone,
    Street,
    City,
    Iban,
    TaxId,
    /// Sozialversicherungs-, Kranken- und Ausweisnummern (DE/AT/CH; früher nur AHV)
    #[serde(alias = "Ahv")]
    SocialId,
    Card,
    Birthdate,
    Ip,
    Company,
    Url,
    Custom,
}

impl Kind {
    pub const ALL: [Kind; 14] = [
        Kind::Name,
        Kind::Email,
        Kind::Phone,
        Kind::Street,
        Kind::City,
        Kind::Iban,
        Kind::TaxId,
        Kind::SocialId,
        Kind::Birthdate,
        Kind::Card,
        Kind::Ip,
        Kind::Company,
        Kind::Url,
        Kind::Custom,
    ];

    /// Label im Platzhalter, z. B. [EMAIL_1]
    pub fn token_label(self) -> &'static str {
        match self {
            Kind::Name => "NAME",
            Kind::Email => "EMAIL",
            Kind::Phone => "TELEFON",
            Kind::Street => "ADRESSE",
            Kind::City => "ORT",
            Kind::Iban => "IBAN",
            Kind::Card => "KARTE",
            Kind::TaxId => "STEUER_ID",
            Kind::SocialId => "VERSICHERUNG_NR",
            Kind::Birthdate => "GEBURTSDATUM",
            Kind::Ip => "IP",
            Kind::Company => "FIRMA",
            Kind::Url => "LINK",
            Kind::Custom => "BEGRIFF",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Kind::Name => "Namen",
            Kind::Email => "E-Mail-Adressen",
            Kind::Phone => "Telefonnummern",
            Kind::Street => "Straßen & Hausnummern",
            Kind::City => "PLZ & Ort",
            Kind::Iban => "IBAN / Kontonummern",
            Kind::Card => "Kreditkarten",
            Kind::TaxId => "Steuer-ID & USt-IdNr.",
            Kind::SocialId => "Versicherungs- & Ausweis-Nr.",
            Kind::Birthdate => "Geburtsdaten",
            Kind::Ip => "IP-Adressen",
            Kind::Company => "Firmennamen (AG, GmbH …)",
            Kind::Url => "Links / URLs",
            Kind::Custom => "Eigene Begriffe",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Kind::Name => "Name",
            Kind::Email => "E-Mail",
            Kind::Phone => "Telefon",
            Kind::Street => "Adresse",
            Kind::City => "Ort",
            Kind::Iban => "IBAN",
            Kind::Card => "Karte",
            Kind::TaxId => "Steuer-Nr.",
            Kind::SocialId => "Versicherungs-Nr.",
            Kind::Birthdate => "Geburtsdatum",
            Kind::Ip => "IP",
            Kind::Company => "Firma",
            Kind::Url => "Link",
            Kind::Custom => "Begriff",
        }
    }

    pub fn default_on(self) -> bool {
        !matches!(self, Kind::Company | Kind::Url)
    }

    fn priority(self) -> u8 {
        match self {
            Kind::Custom => 100,
            Kind::Email => 90,
            Kind::Url => 85,
            Kind::Iban => 80,
            Kind::TaxId => 79,
            Kind::SocialId => 78,
            Kind::Card => 75,
            Kind::Ip => 70,
            Kind::Birthdate => 65,
            Kind::Phone => 60,
            Kind::Street => 55,
            Kind::Company => 50,
            Kind::City => 45,
            Kind::Name => 40,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Span {
    pub start: usize,
    pub end: usize,
    pub kind: Kind,
}

pub struct DetectOptions<'a> {
    pub enabled: &'a HashSet<Kind>,
    pub custom_terms: &'a [String],
    pub allow_terms: &'a [String],
    /// Bereits bekannte Werte (aus früheren Anonymisierungen) – werden überall wieder erkannt.
    pub known: &'a [(String, Kind)],
}

fn re(cell: &'static OnceLock<Regex>, pat: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pat).expect("regex"))
}

macro_rules! rx {
    ($pat:expr) => {{
        static CELL: OnceLock<Regex> = OnceLock::new();
        re(&CELL, $pat)
    }};
}

const FIRST_NAMES: &[&str] = &[
    "Aaron",
    "Achim",
    "Adam",
    "Adele",
    "Adolf",
    "Adrian",
    "Agnes",
    "Ahmed",
    "Aileen",
    "Alain",
    "Alban",
    "Albert",
    "Albin",
    "Alessandro",
    "Alessia",
    "Alex",
    "Alexa",
    "Alexander",
    "Alexandra",
    "Alexia",
    "Alfons",
    "Alfred",
    "Ali",
    "Alice",
    "Alina",
    "Alma",
    "Alois",
    "Amanda",
    "Ambros",
    "Amelie",
    "Amina",
    "Amir",
    "Anastasia",
    "Andi",
    "Andre",
    "Andrea",
    "Andreas",
    "Andrej",
    "André",
    "Angela",
    "Angelika",
    "Angelo",
    "Anita",
    "Anja",
    "Anke",
    "Anna",
    "Annabelle",
    "Annalena",
    "Anne",
    "Annemarie",
    "Annette",
    "Annika",
    "Antje",
    "Anton",
    "Antonia",
    "Antonio",
    "Ariane",
    "Armin",
    "Arne",
    "Arno",
    "Arnold",
    "Arthur",
    "Astrid",
    "Aurelia",
    "Axel",
    "Ayla",
    "Barbara",
    "Bastian",
    "Beat",
    "Beatrice",
    "Beatrix",
    "Ben",
    "Benedikt",
    "Benjamin",
    "Benno",
    "Bernd",
    "Bernhard",
    "Bertha",
    "Bettina",
    "Bianca",
    "Birgit",
    "Björn",
    "Bodo",
    "Boris",
    "Brian",
    "Brigitte",
    "Britta",
    "Bruno",
    "Burkhard",
    "Calvin",
    "Camilla",
    "Camille",
    "Carina",
    "Carl",
    "Carla",
    "Carlo",
    "Carlos",
    "Carmen",
    "Carolin",
    "Caroline",
    "Carsten",
    "Catalina",
    "Catherine",
    "Cecile",
    "Celine",
    "Chantal",
    "Charlotte",
    "Chiara",
    "Chris",
    "Christa",
    "Christel",
    "Christian",
    "Christiane",
    "Christina",
    "Christine",
    "Christof",
    "Christoph",
    "Christopher",
    "Cindy",
    "Clara",
    "Claude",
    "Claudia",
    "Claus",
    "Clemens",
    "Colin",
    "Conny",
    "Constanze",
    "Corinne",
    "Cornelia",
    "Cyril",
    "Cédric",
    "Céline",
    "Dagmar",
    "Damian",
    "Dana",
    "Daniel",
    "Daniela",
    "Daniele",
    "Dario",
    "Darius",
    "David",
    "Debora",
    "Denise",
    "Dennis",
    "Detlef",
    "Diana",
    "Dieter",
    "Dietmar",
    "Dimitri",
    "Dina",
    "Dirk",
    "Dolores",
    "Dominic",
    "Dominik",
    "Dominique",
    "Dora",
    "Doris",
    "Dorothea",
    "Dorothee",
    "Dragan",
    "Ebru",
    "Eckhard",
    "Edgar",
    "Edith",
    "Edmund",
    "Eduard",
    "Egon",
    "Elena",
    "Elias",
    "Elif",
    "Elisabeth",
    "Elke",
    "Ella",
    "Ellen",
    "Elmar",
    "Elsa",
    "Elvira",
    "Emanuel",
    "Emil",
    "Emilia",
    "Emilie",
    "Emily",
    "Emine",
    "Emma",
    "Enrico",
    "Enzo",
    "Eric",
    "Erich",
    "Erik",
    "Erika",
    "Ernst",
    "Erwin",
    "Esra",
    "Esther",
    "Eugen",
    "Eva",
    "Ewald",
    "Fabian",
    "Fabienne",
    "Fabio",
    "Fatima",
    "Felicitas",
    "Felix",
    "Ferdinand",
    "Filip",
    "Finn",
    "Fiona",
    "Flavia",
    "Florian",
    "Flurin",
    "Francesca",
    "Francesco",
    "Franco",
    "Frank",
    "Franz",
    "Franziska",
    "François",
    "Frederik",
    "Frieda",
    "Friedrich",
    "Fritz",
    "Fynn",
    "Gabi",
    "Gabriel",
    "Gabriela",
    "Gabriele",
    "Gaby",
    "Georg",
    "Georges",
    "Gerald",
    "Geraldine",
    "Gerda",
    "Gerhard",
    "Gernot",
    "Gerrit",
    "Gert",
    "Gertrud",
    "Gian",
    "Gianluca",
    "Gianni",
    "Gilbert",
    "Gina",
    "Gisela",
    "Giulia",
    "Giuseppe",
    "Gottfried",
    "Gregor",
    "Greta",
    "Gudrun",
    "Guido",
    "Gunnar",
    "Gustav",
    "Günter",
    "Günther",
    "Hanna",
    "Hannah",
    "Hannes",
    "Hans",
    "Hansjörg",
    "Hanspeter",
    "Harald",
    "Harry",
    "Hartmut",
    "Hedwig",
    "Heidi",
    "Heike",
    "Heiko",
    "Heinrich",
    "Heinz",
    "Helen",
    "Helena",
    "Helga",
    "Helmut",
    "Hendrik",
    "Henning",
    "Henri",
    "Henrik",
    "Henry",
    "Herbert",
    "Hermann",
    "Hilde",
    "Holger",
    "Horst",
    "Hubert",
    "Hugo",
    "Ian",
    "Ida",
    "Ilona",
    "Ilse",
    "Ina",
    "Ines",
    "Inga",
    "Inge",
    "Ingo",
    "Ingrid",
    "Inès",
    "Irene",
    "Irina",
    "Iris",
    "Isabel",
    "Isabella",
    "Isabelle",
    "Ismail",
    "Ivan",
    "Jacob",
    "Jacqueline",
    "Jakob",
    "Jakub",
    "James",
    "Jan",
    "Jana",
    "Janine",
    "Janis",
    "Janosch",
    "Jaqueline",
    "Jasmin",
    "Jasper",
    "Jean",
    "Jean-Luc",
    "Jean-Pierre",
    "Jeannette",
    "Jelena",
    "Jennifer",
    "Jens",
    "Jeremias",
    "Jessica",
    "Joachim",
    "Jochen",
    "Joel",
    "Johann",
    "Johanna",
    "Johannes",
    "John",
    "Jolanda",
    "Jonas",
    "Jonathan",
    "Jorge",
    "Josef",
    "Josefine",
    "Josephine",
    "Judith",
    "Julia",
    "Julian",
    "Juliane",
    "Julie",
    "Julien",
    "Justin",
    "Justus",
    "Jörg",
    "Jürg",
    "Jürgen",
    "Kai",
    "Karin",
    "Karl",
    "Karla",
    "Karolina",
    "Kaspar",
    "Katharina",
    "Kathrin",
    "Katja",
    "Katrin",
    "Kerstin",
    "Kevin",
    "Kilian",
    "Kim",
    "Kirsten",
    "Klara",
    "Klaus",
    "Konrad",
    "Konstantin",
    "Kristina",
    "Kurt",
    "Kübra",
    "Lara",
    "Larissa",
    "Lars",
    "Laura",
    "Laurent",
    "Laurin",
    "Lea",
    "Lena",
    "Leni",
    "Lennart",
    "Leo",
    "Leon",
    "Leonard",
    "Leonie",
    "Lia",
    "Liam",
    "Liliane",
    "Lina",
    "Linda",
    "Lino",
    "Lisa",
    "Livia",
    "Lorenz",
    "Lotte",
    "Louis",
    "Louisa",
    "Luana",
    "Luca",
    "Lucas",
    "Lucia",
    "Lucie",
    "Ludwig",
    "Luis",
    "Luisa",
    "Luise",
    "Luka",
    "Lukas",
    "Lutz",
    "Lydia",
    "Madeleine",
    "Magdalena",
    "Maik",
    "Malte",
    "Mandy",
    "Manfred",
    "Manuel",
    "Manuela",
    "Mara",
    "Marc",
    "Marcel",
    "Marco",
    "Marcus",
    "Mareike",
    "Margarete",
    "Margrit",
    "Maria",
    "Marianne",
    "Marie",
    "Marie-Louise",
    "Mariella",
    "Marina",
    "Mario",
    "Marion",
    "Marius",
    "Mark",
    "Marko",
    "Markus",
    "Marlene",
    "Marlies",
    "Marta",
    "Martha",
    "Martin",
    "Martina",
    "Mathias",
    "Mathilde",
    "Matteo",
    "Matthias",
    "Mattia",
    "Maurice",
    "Mauro",
    "Max",
    "Maximilian",
    "Maya",
    "Mehmet",
    "Meike",
    "Melanie",
    "Melina",
    "Melissa",
    "Mia",
    "Michael",
    "Michel",
    "Michelle",
    "Mike",
    "Mila",
    "Milan",
    "Mira",
    "Miriam",
    "Mirjam",
    "Monika",
    "Moritz",
    "Muriel",
    "Nadia",
    "Nadine",
    "Nadja",
    "Natalie",
    "Nathalie",
    "Nele",
    "Nick",
    "Nico",
    "Nicole",
    "Niklas",
    "Nikola",
    "Nikolai",
    "Nikolaus",
    "Nils",
    "Nina",
    "Noah",
    "Noemi",
    "Nora",
    "Norbert",
    "Norman",
    "Olaf",
    "Olga",
    "Oliver",
    "Olivia",
    "Olivier",
    "Oskar",
    "Otto",
    "Paola",
    "Paolo",
    "Pascal",
    "Patricia",
    "Patrick",
    "Patrizia",
    "Paul",
    "Paula",
    "Pauline",
    "Peer",
    "Peter",
    "Petra",
    "Phil",
    "Philipp",
    "Philippe",
    "Pia",
    "Pierre",
    "Pius",
    "Rafael",
    "Rahel",
    "Rainer",
    "Ralf",
    "Ralph",
    "Raphael",
    "Raphaela",
    "Rebecca",
    "Regina",
    "Reinhard",
    "Reinhold",
    "Renate",
    "Rene",
    "René",
    "Res",
    "Reto",
    "Richard",
    "Rico",
    "Rita",
    "Robert",
    "Robin",
    "Roger",
    "Roland",
    "Rolf",
    "Roman",
    "Romy",
    "Ronja",
    "Ronny",
    "Rosa",
    "Rosemarie",
    "Rudolf",
    "Ruedi",
    "Ruth",
    "Rüdiger",
    "Sabina",
    "Sabine",
    "Sabrina",
    "Salome",
    "Samira",
    "Samuel",
    "Sandra",
    "Sanja",
    "Sara",
    "Sarah",
    "Sascha",
    "Sebastian",
    "Selina",
    "Serafina",
    "Sergio",
    "Severin",
    "Siegfried",
    "Sigrid",
    "Silke",
    "Silvan",
    "Silvia",
    "Silvio",
    "Simon",
    "Simone",
    "Sina",
    "Sofia",
    "Sophia",
    "Sophie",
    "Stefan",
    "Stefanie",
    "Steffen",
    "Steffi",
    "Stella",
    "Stephan",
    "Stephanie",
    "Susanna",
    "Susanne",
    "Sven",
    "Svenja",
    "Sybille",
    "Sylvia",
    "Tamara",
    "Tanja",
    "Tatjana",
    "Theo",
    "Theresa",
    "Therese",
    "Thierry",
    "Thilo",
    "Thomas",
    "Thorsten",
    "Tiago",
    "Till",
    "Tim",
    "Timo",
    "Tina",
    "Tino",
    "Tobias",
    "Tom",
    "Tomas",
    "Toni",
    "Torsten",
    "Tristan",
    "Udo",
    "Ueli",
    "Ulla",
    "Ulrich",
    "Ulrike",
    "Urs",
    "Ursula",
    "Uta",
    "Ute",
    "Uwe",
    "Valentin",
    "Valentina",
    "Valerie",
    "Vanessa",
    "Vera",
    "Verena",
    "Viktor",
    "Viktoria",
    "Vincent",
    "Vivienne",
    "Walter",
    "Waltraud",
    "Wendelin",
    "Werner",
    "Wilhelm",
    "Willi",
    "Wolfgang",
    "Xaver",
    "Yannick",
    "Yara",
    "Yasmin",
    "Yves",
    "Yvonne",
    "Zoe",
    "Zoé",
];

/// Wörter, die nach einer Anrede oder Grussformel kein Name sind.
const STOP_WORDS: &[&str] = &[
    "Grüsse", "Grüße", "Gruss", "Gruß", "Grüssen", "Grüßen", "Kolleginnen", "Kollegen", "Team", "Alle",
    "Leute", "Freunde", "Damen", "Herren", "Zusammen", "Frau", "Herr", "Herrn", "Kunde", "Kundin", "Kunden",
    "Teilnehmende", "Mitglieder", "Community", "Support", "Morgen", "Abend", "Tag", "Welt", "Sir", "Madam",
    "All", "Everyone", "There", "Team,", "Mitarbeitende", "Eltern", "Liebe", "Lieber", "Sehr", "Geehrte",
    "Geehrter", "Und", "Danke", "Vielen", "Beste", "Besten", "Herzliche", "Freundliche", "Gerne", "Ich", "Wir",
    "Sie", "Du", "Ihr", "Ihnen", "Dir", "Euch", "Hallo", "Grüezi", "Merci", "Thanks", "Regards", "Best",
    "Kind", "Viele", "Schöne", "Schönen", "Bis", "Bald", "Mit", "Am", "Im", "Der", "Die", "Das", "Bitte",
    "Anbei", "Wie", "Was", "Wann", "Wo", "Heute", "Gestern", "Montag", "Dienstag", "Mittwoch", "Donnerstag",
    "Freitag", "Samstag", "Sonntag", "Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August",
    "September", "Oktober", "November", "Dezember", "Ihre", "Ihr", "Euer", "Eure", "Dein", "Deine", "Mein",
    "Meine", "Unser", "Unsere", "Gesendet", "Von", "An", "Betreff", "Cc", "Datum", "Tel", "Telefon", "Mobile",
    "Mobil", "E-Mail", "Email", "Web", "Www", "Adresse", "Postfach", "CEO", "Geschäftsführer", "Inhaber",
];

fn is_stop(w: &str) -> bool {
    let w = w.trim_end_matches([',', '.', '!', ':', ';']);
    STOP_WORDS.iter().any(|s| s.eq_ignore_ascii_case(w))
}

fn is_first_name(w: &str) -> bool {
    static SET: OnceLock<HashSet<&'static str>> = OnceLock::new();
    let set = SET.get_or_init(|| FIRST_NAMES.iter().copied().collect());
    // Doppelnamen: "Anna-Lena" → Teil prüfen
    set.contains(w) || w.split('-').next().map(|p| p != w && set.contains(p)).unwrap_or(false)
}

fn is_cap_word(w: &str) -> bool {
    let mut ch = w.chars();
    match ch.next() {
        Some(c) if c.is_uppercase() => {}
        _ => return false,
    }
    w.chars().count() >= 2
        && w.chars().all(|c| c.is_alphabetic() || c == '-' || c == '\'')
        && w.chars().skip(1).any(|c| c.is_lowercase())
}

fn iban_ok(raw: &str) -> bool {
    let s: String = raw.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_uppercase();
    if s.len() < 15 || s.len() > 34 {
        return false;
    }
    let rearranged = format!("{}{}", &s[4..], &s[..4]);
    let mut rem: u32 = 0;
    for c in rearranged.chars() {
        let v = if c.is_ascii_digit() {
            c.to_digit(10).unwrap()
        } else if c.is_ascii_uppercase() {
            c as u32 - 'A' as u32 + 10
        } else {
            return false;
        };
        let digits = if v >= 10 { 2 } else { 1 };
        rem = (rem * 10u32.pow(digits) + v) % 97;
    }
    rem == 1
}

fn luhn_ok(raw: &str) -> bool {
    let d: Vec<u32> = raw.chars().filter_map(|c| c.to_digit(10)).collect();
    if d.len() < 13 || d.len() > 19 {
        return false;
    }
    if d.iter().all(|x| *x == d[0]) {
        return false;
    }
    let mut sum = 0;
    for (i, v) in d.iter().rev().enumerate() {
        let mut x = *v;
        if i % 2 == 1 {
            x *= 2;
            if x > 9 {
                x -= 9;
            }
        }
        sum += x;
    }
    sum % 10 == 0
}

fn ddmmyy_ok(d: &str) -> bool {
    if d.len() != 6 {
        return false;
    }
    let dd: u32 = d[0..2].parse().unwrap_or(0);
    let mm: u32 = d[2..4].parse().unwrap_or(0);
    (1..=31).contains(&dd) && (1..=12).contains(&mm)
}

/// Deutsche Steuer-ID: Prüfziffer nach ISO 7064 Mod 11,10; eine Ziffer kommt 2–3× vor.
fn steuer_id_ok(d: &str) -> bool {
    let digits: Vec<u32> = d.chars().filter_map(|c| c.to_digit(10)).collect();
    if digits.len() != 11 || digits[0] == 0 {
        return false;
    }
    let mut counts = [0u8; 10];
    for x in &digits[..10] {
        counts[*x as usize] += 1;
    }
    let multi = counts.iter().filter(|c| **c >= 2).count();
    if multi != 1 || counts.iter().any(|c| *c > 3) {
        return false;
    }
    let mut product = 10;
    for x in &digits[..10] {
        let mut sum = (x + product) % 10;
        if sum == 0 {
            sum = 10;
        }
        product = (sum * 2) % 11;
    }
    let check = (11 - product) % 10;
    check == digits[10]
}

/// Krankenversichertennummer: Buchstabe + 8 Ziffern + Prüfziffer
fn kvnr_ok(s: &str) -> bool {
    let mut chars = s.chars();
    let letter = chars.next().unwrap_or('0');
    if !letter.is_ascii_uppercase() {
        return false;
    }
    let n = letter as u32 - 'A' as u32 + 1;
    let mut seq: Vec<u32> = vec![n / 10, n % 10];
    let rest: Vec<u32> = chars.filter_map(|c| c.to_digit(10)).collect();
    if rest.len() != 9 {
        return false;
    }
    seq.extend(&rest[..8]);
    let mut sum = 0;
    for (i, x) in seq.iter().enumerate() {
        let mut v = x * if i % 2 == 0 { 1 } else { 2 };
        if v > 9 {
            v = v / 10 + v % 10;
        }
        sum += v;
    }
    sum % 10 == rest[8]
}

/// Österreichische SVNR: 3 Ziffern + Prüfziffer + Geburtsdatum TTMMJJ
fn at_svnr_ok(s: &str) -> bool {
    let d: Vec<u32> = s.chars().filter_map(|c| c.to_digit(10)).collect();
    if d.len() != 10 || d[0] == 0 {
        return false;
    }
    let date: String = d[4..].iter().map(|x| char::from_digit(*x, 10).unwrap()).collect();
    if !ddmmyy_ok(&date) {
        return false;
    }
    let w = [3, 7, 9, 0, 5, 8, 4, 2, 1, 6];
    let sum: u32 = d.iter().zip(w.iter()).map(|(a, b)| a * b).sum();
    sum % 11 == d[3]
}

fn digit_count(s: &str) -> usize {
    s.chars().filter(|c| c.is_ascii_digit()).count()
}

/// Findet alle schützenswerten Stellen im Text (Byte-Offsets, nicht überlappend, sortiert).
pub fn detect(text: &str, opt: &DetectOptions) -> Vec<Span> {
    let mut c: Vec<Span> = Vec::new();
    let on = |k: Kind| opt.enabled.contains(&k);
    let push = |c: &mut Vec<Span>, s: usize, e: usize, k: Kind| {
        if e > s {
            c.push(Span { start: s, end: e, kind: k });
        }
    };

    // Eigene Begriffe (immer, wenn vorhanden)
    for term in opt.custom_terms {
        let t = term.trim();
        if t.len() < 2 {
            continue;
        }
        if let Ok(r) = Regex::new(&format!(r"(?i)\b{}\b", regex::escape(t))) {
            for m in r.find_iter(text) {
                push(&mut c, m.start(), m.end(), Kind::Custom);
            }
        }
    }

    // Bereits bekannte Werte wiederfinden (Konsistenz über mehrere Kopien)
    for (val, kind) in opt.known {
        if val.chars().count() < 3 {
            continue;
        }
        let pat = if *kind == Kind::Email {
            format!(r"(?i){}", regex::escape(val))
        } else {
            format!(r"\b{}\b", regex::escape(val))
        };
        if let Ok(r) = Regex::new(&pat) {
            for m in r.find_iter(text) {
                push(&mut c, m.start(), m.end(), *kind);
            }
        }
    }

    if on(Kind::Url) {
        for m in rx!(r#"(?i)\bhttps?://[^\s<>"')\]]+"#).find_iter(text) {
            push(&mut c, m.start(), m.end(), Kind::Url);
        }
    }

    let email_re = rx!(r"(?i)\b[a-z0-9._%+\-]+@[a-z0-9.\-]+\.[a-z]{2,}\b");
    let mut email_name_parts: Vec<String> = Vec::new();
    if on(Kind::Email) {
        for m in email_re.find_iter(text) {
            push(&mut c, m.start(), m.end(), Kind::Email);
            // anna.muster@… → Namensteile merken
            let local = m.as_str().split('@').next().unwrap_or("");
            let parts: Vec<&str> = local.split(['.', '_', '-']).collect();
            if parts.len() >= 2 && parts.iter().all(|p| p.len() >= 2 && p.chars().all(|c| c.is_alphabetic())) {
                for p in parts {
                    let mut cs = p.chars();
                    if let Some(f) = cs.next() {
                        email_name_parts.push(f.to_uppercase().collect::<String>() + &cs.as_str().to_lowercase());
                    }
                }
            }
        }
    }

    if on(Kind::Iban) {
        for m in rx!(r"\b[A-Z]{2}\d{2}(?:[ ]?[A-Z0-9]{4}){2,7}(?:[ ]?[A-Z0-9]{1,4})?\b").find_iter(text) {
            if iban_ok(m.as_str()) {
                push(&mut c, m.start(), m.end(), Kind::Iban);
            }
        }
    }

    if on(Kind::SocialId) {
        // CH: AHV-Nummer 756.xxxx.xxxx.xx
        for m in rx!(r"\b756[. ]?\d{4}[. ]?\d{4}[. ]?\d{2}\b").find_iter(text) {
            push(&mut c, m.start(), m.end(), Kind::SocialId);
        }
        // DE: Rentenversicherungsnummer, z. B. 65 170839 J 003 (Mitte = Geburtsdatum TTMMJJ)
        for m in rx!(r"\b\d{2}[ ]?\d{6}[ ]?[A-Z][ ]?\d{3}\b").find_iter(text) {
            let d: String = m.as_str().chars().filter(|c| c.is_ascii_digit()).collect();
            if ddmmyy_ok(&d[2..8]) {
                push(&mut c, m.start(), m.end(), Kind::SocialId);
            }
        }
        // DE: Krankenversichertennummer, z. B. A123456780 (mit Prüfziffer)
        for m in rx!(r"\b[A-Z]\d{9}\b").find_iter(text) {
            if kvnr_ok(m.as_str()) {
                push(&mut c, m.start(), m.end(), Kind::SocialId);
            }
        }
        // AT: Sozialversicherungsnummer 1237 010180 (mit Prüfziffer)
        for m in rx!(r"\b\d{4}[ ]?\d{6}\b").find_iter(text) {
            if at_svnr_ok(m.as_str()) {
                push(&mut c, m.start(), m.end(), Kind::SocialId);
            }
        }
        // Beschriftete Ausweis-, Pass- oder Versichertennummern
        for cap in rx!(r"(?i)\b(?:personalausweis(?:nummer|-nr\.?|nr\.?)?|ausweis(?:nummer|-nr\.?|nr\.?)|reisepass(?:nummer|-nr\.?|nr\.?)?|passnummer|pass-nr\.?|versichertennummer|versicherungsnummer|sozialversicherungsnummer|svnr|rv-nummer)[ \t]*:?[ \t]*([A-Z0-9][A-Z0-9 ]{6,14}[A-Z0-9])").captures_iter(text) {
            let g = cap.get(1).unwrap();
            if digit_count(g.as_str()) >= 4 {
                push(&mut c, g.start(), g.end(), Kind::SocialId);
            }
        }
    }

    if on(Kind::TaxId) {
        // DE: Steuerliche Identifikationsnummer (11 Ziffern, Prüfziffer ISO 7064)
        for m in rx!(r"\b[1-9]\d(?:[ ]?\d{3}){3}\b").find_iter(text) {
            let d: String = m.as_str().chars().filter(|c| c.is_ascii_digit()).collect();
            if d.len() == 11 && steuer_id_ok(&d) {
                push(&mut c, m.start(), m.end(), Kind::TaxId);
            }
        }
        // Steuernummer (beschriftet), z. B. 21/815/08150 oder 2181508150
        for cap in rx!(r"(?i)\b(?:steuernummer|steuer-nr\.?|st\.?-?nr\.?|steuer-id|steuerid|identifikationsnummer|tin)[ \t]*:?[ \t]*(\d{2,3}/\d{3,4}/\d{4,5}|\d[\d ]{8,14}\d)").captures_iter(text) {
            let g = cap.get(1).unwrap();
            push(&mut c, g.start(), g.end(), Kind::TaxId);
        }
        // Umsatzsteuer-ID: DE, AT, CH
        for m in rx!(r"\b(?:DE ?\d{9}|ATU ?\d{8}|CHE[- ]?\d{3}\.\d{3}\.\d{3}(?: ?(?:MWST|TVA|IVA))?)\b").find_iter(text) {
            push(&mut c, m.start(), m.end(), Kind::TaxId);
        }
    }

    if on(Kind::Card) {
        for m in rx!(r"\b\d(?:[ -]?\d){12,18}\b").find_iter(text) {
            if luhn_ok(m.as_str()) {
                push(&mut c, m.start(), m.end(), Kind::Card);
            }
        }
    }

    if on(Kind::Ip) {
        for m in rx!(r"\b(?:(?:25[0-5]|2[0-4]\d|1?\d?\d)\.){3}(?:25[0-5]|2[0-4]\d|1?\d?\d)\b").find_iter(text) {
            push(&mut c, m.start(), m.end(), Kind::Ip);
        }
    }

    if on(Kind::Birthdate) {
        for cap in rx!(r"(?i)(?:geb\.|geboren(?:\s+am)?|geburtsdatum\s*:?|date of birth\s*:?|dob\s*:?|born(?:\s+on)?)\s*(\d{1,2}[./-]\s?\d{1,2}[./-]\s?\d{2,4}|\d{1,2}\.\s?[A-ZÄÖÜa-zäöü]+\s+\d{4})").captures_iter(text) {
            let g = cap.get(1).unwrap();
            push(&mut c, g.start(), g.end(), Kind::Birthdate);
        }
    }

    if on(Kind::Phone) {
        let intl = rx!(r"(?:\+|\b00)\d{1,3}[ \t./-]?(?:\(0\)[ \t./-]?)?\d{1,4}(?:[ \t./-]?\d{2,4}){1,4}\b");
        let nat = rx!(r"\b0\d{1,4}(?:[ \t./-]?\d{2,4}){2,4}\b");
        for m in rx!(r"\(0\d{2,5}\)[ ]?\d{3,8}(?:[ -]?\d{2,5})?").find_iter(text) {
            if (8..=13).contains(&digit_count(m.as_str())) {
                push(&mut c, m.start(), m.end(), Kind::Phone);
            }
        }
        let date = rx!(r"\d{1,2}\.\d{1,2}\.\d{2,4}");
        for m in intl.find_iter(text).chain(nat.find_iter(text)) {
            let d = digit_count(m.as_str());
            if (9..=15).contains(&d) && !date.is_match(m.as_str()) {
                push(&mut c, m.start(), m.end(), Kind::Phone);
            }
        }
        // "Tel: 123 45 67" o. ä.
        for cap in rx!(r"(?i)\b(?:tel|telefon|phone|mobile?|natel|handy|fax)\.?\s*:?\s*(\+?[\d][\d\p{Zs}\t./()-]{5,20}\d)").captures_iter(text) {
            let g = cap.get(1).unwrap();
            if digit_count(g.as_str()) >= 7 {
                push(&mut c, g.start(), g.end(), Kind::Phone);
            }
        }
    }

    if on(Kind::Street) {
        let p1 = rx!(r"\b(?:[A-ZÄÖÜ][\p{L}\-]+[ \t])?[A-ZÄÖÜ][\p{L}\-]*(?:strasse|straße|str\.|weg|gasse|platz|allee|ring|rain|halde|graben|damm|ufer|steig|pfad|matte|hof|quai|berg)[ ]+\d{1,4}[ ]?[a-zA-Z]?\b");
        let p2 = rx!(r"\b[A-ZÄÖÜ][\p{L}\-]+[ \t](?:Strasse|Straße|Str\.|Weg|Gasse|Platz|Allee|Ring)[ ]+\d{1,4}[ ]?[a-zA-Z]?\b");
        let p3 = rx!(r"\b(?:Rue|Avenue|Av\.|Chemin|Ch\.|Route|Rte|Via|Place|Boulevard|Bd)[ \t]+(?:de[ \t]+|du[ \t]+|des[ \t]+|la[ \t]+|l')?[\p{L}'\- ]{2,30}?[ \t]\d{1,4}[a-z]?\b");
        let p4 = rx!(r"\b\d{1,5}[ \t]+[A-Z][\p{L}]+(?:[ \t][A-Z][\p{L}]+)?[ \t](?:Street|St\.|Avenue|Ave\.|Road|Rd\.|Lane|Drive|Dr\.)");
        let p5 = rx!(r"\b(?:Postfach|Case postale|P\.?O\.? Box)[ \t]+\d{1,6}\b");
        for r in [p1, p2, p3, p4, p5] {
            for m in r.find_iter(text) {
                // Nicht der Anfang eines Datums (z. B. "Eiberg 02.12.2026")
                let rest = &text[m.end()..];
                if rest.starts_with('.') && rest[1..].chars().next().is_some_and(|c| c.is_ascii_digit()) {
                    continue;
                }
                push(&mut c, m.start(), m.end(), Kind::Street);
            }
        }
    }

    if on(Kind::City) {
        // PLZ + Ort: am Zeilenanfang, nach Komma oder mit Länderkürzel
        let r = rx!(r"(?m)(?:^[ \t]*|,[ \t]*|\b(?:CH|D|DE|A|AT|FL)-)(\d{4,5}[ \t]+[A-ZÄÖÜ][\p{L}\-]+(?:[ \t](?:am|an|im|bei|ob|sur|près)[ \t][A-ZÄÖÜ][\p{L}\-]+|[ \t][A-ZÄÖÜ][\p{L}\-]+)?)");
        for cap in r.captures_iter(text) {
            let g = cap.get(1).unwrap();
            let word = g.as_str().split_whitespace().nth(1).unwrap_or("");
            // In Änderungslisten ist „2026 Version 0.2.4“ keine Adresse.
            let version = word == "Version" && text[g.end()..].trim_start_matches([' ', '\t'])
                .starts_with(|c: char| c.is_ascii_digit());
            if !is_stop(word) && !version {
                push(&mut c, g.start(), g.end(), Kind::City);
            }
        }
    }

    if on(Kind::Company) {
        for m in rx!(r"\b(?:[A-ZÄÖÜ0-9][\p{L}0-9&\-]*\s){1,3}(?:AG|GmbH|SA|Sàrl|KG|Inc\.?|Ltd\.?|LLC|SE|e\.V\.)(?:\s&\sCo\.\sKG)?").find_iter(text) {
            push(&mut c, m.start(), m.end(), Kind::Company);
        }
    }

    if on(Kind::Name) {
        detect_names(text, &mut c, &email_name_parts);
        propagate_names(text, &mut c);
    }

    // Ausnahmen entfernen
    let allow: Vec<String> = opt.allow_terms.iter().map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty()).collect();
    if !allow.is_empty() {
        c.retain(|s| !allow.contains(&text[s.start..s.end].trim().to_lowercase()));
    }

    // Eigene Begriffe dürfen reguläre Treffer erweitern, aber nie verkürzen.
    let (custom, rules): (Vec<_>, Vec<_>) = c.into_iter().partition(|s| s.kind == Kind::Custom);
    let mut spans = resolve(rules);
    if custom.is_empty() { return spans; }
    spans.extend(custom);
    spans.sort_by_key(|s| (s.start, std::cmp::Reverse(s.end)));
    let mut merged: Vec<Span> = Vec::new();
    for span in spans {
        if let Some(last) = merged.last_mut() && span.start < last.end {
            if span.end > last.end {
                last.end = span.end;
                last.kind = Kind::Custom;
            }
        } else {
            merged.push(span);
        }
    }
    merged
}

fn word_spans(text: &str, from: usize, max_words: usize) -> Vec<(usize, usize)> {
    // Wörter ab `from` auf derselben Zeile
    let mut out = Vec::new();
    let line_end = text[from..].find('\n').map(|i| from + i).unwrap_or(text.len());
    let seg = &text[from..line_end];
    let mut idx = 0;
    for w in seg.split(' ') {
        if out.len() >= max_words {
            break;
        }
        if !w.is_empty() {
            out.push((from + idx, from + idx + w.len()));
        }
        idx += w.len() + 1;
    }
    out
}

fn clean_word(text: &str, (s, e): (usize, usize)) -> (usize, usize) {
    let w = &text[s..e];
    let t = w.trim_end_matches(|c: char| !c.is_alphanumeric());
    let lead = w.len() - w.trim_start_matches(|c: char| !c.is_alphanumeric()).len();
    (s + lead, s + t.len().max(lead))
}

/// Name ab Position: 1–2 grossgeschriebene Wörter (2. nur, wenn 1. ein Vorname oder nach Anrede/Gruss).
fn take_name(text: &str, from: usize, allow_two: bool) -> Option<(usize, usize)> {
    let ws = word_spans(text, from, 3);
    let mut iter = ws.into_iter();
    let first = clean_word(text, iter.next()?);
    let w1 = &text[first.0..first.1];
    if !is_cap_word(w1) || is_stop(w1) {
        return None;
    }
    let raw_first_end = first.1;
    let mut end = first.1;
    // Kein Satzzeichen direkt nach dem ersten Wort → zweites Wort prüfen
    let after = text[raw_first_end..].chars().next();
    if after == Some(' ') {
        if let Some(sec) = iter.next() {
            let sec = clean_word(text, sec);
            let w2 = &text[sec.0..sec.1];
            if is_cap_word(w2) && !is_stop(w2) && (allow_two || is_first_name(w1)) {
                end = sec.1;
            }
        }
    }
    Some((first.0, end))
}

fn detect_names(text: &str, c: &mut Vec<Span>, email_parts: &[String]) {
    let push = |c: &mut Vec<Span>, s: usize, e: usize| {
        if e > s {
            c.push(Span { start: s, end: e, kind: Kind::Name });
        }
    };

    // Anrede mit Titel: Herr/Frau/Dr. …
    for m in rx!(r"\b(?:Herrn?|Frau|Hr\.|Fr\.|Mr\.?|Mrs\.?|Ms\.?|Monsieur|Madame|Signora?|Signor)\s+(?:(?:Dr\.|Prof\.|Dr\. med\.)\s+)?").find_iter(text) {
        // Nach Titel ist ein zweites Wort nur bei Vornamen sinnvoll (sonst „Herr Müller Bescheid“)
        if let Some((s, e)) = take_name(text, m.end(), false) {
            push(c, s, e);
        }
    }

    // Begrüssungen am Zeilenanfang
    for m in rx!(r"(?mi)^[ \t]*(?:hallo|hi|hey|liebe|lieber|liebes|guten tag|grüezi|grüss dich|grüß dich|sali|salü|servus|moin|dear|hello|bonjour|ciao|salut|hoi)[ \t]+").find_iter(text) {
        let rest = &text[m.end()..];
        if rest.starts_with("Frau") || rest.starts_with("Herr") {
            continue;
        }
        if let Some((s, e)) = take_name(text, m.end(), true) {
            push(c, s, e);
        }
    }

    // Grussformel → nächste nichtleere Zeile = Name
    let lines: Vec<(usize, &str)> = {
        let mut v = Vec::new();
        let mut off = 0;
        for l in text.split('\n') {
            v.push((off, l));
            off += l.len() + 1;
        }
        v
    };
    let greet = rx!(r"(?i)^\s*(?:(?:liebe|beste|freundliche|herzliche|viele|sonnige|schöne)\s+grü(?:ss|ß)e|grü(?:ss|ß)e|gruss|gruß|mit freundlichen grü(?:ss|ß)en|freundliche grüsse|best regards|kind regards|regards|best|cheers|thanks|danke|merci|herzlich|liebe grüsse|lg|mfg|bis bald|salutations|cordialement|meilleures salutations)\b[^\n]{0,30}$");
    for (i, (_, l)) in lines.iter().enumerate() {
        if greet.is_match(l) {
            let mut j = i + 1;
            while j < lines.len() && lines[j].1.trim().is_empty() {
                j += 1;
            }
            if j < lines.len() {
                let (off, line) = lines[j];
                let t = line.trim_end_matches('\r');
                let words: Vec<&str> = t.split_whitespace().collect();
                if (1..=3).contains(&words.len()) && words.iter().all(|w| is_cap_word(w.trim_end_matches(','))) && !words.iter().any(|w| is_stop(w)) {
                    let lead = t.len() - t.trim_start().len();
                    let end = off + t.trim_end().trim_end_matches(',').len();
                    push(c, off + lead, end);
                }
            }
        }
    }

    // Kopfzeilen: Von: Anna Muster <…>
    for cap in rx!(r#"(?mi)^(?:von|from|an|to|cc|absender|empfänger|de|à)\s*:\s*"?([\p{L}][\p{L}'\- ]{1,40}?)"?\s*<"#).captures_iter(text) {
        let g = cap.get(1).unwrap();
        push(c, g.start(), g.end());
    }

    // Beschriftete Felder: Name: …
    for cap in rx!(r"(?mi)^[ \t]*(?:name|vorname|nachname|vor- und nachname|kontakt|ansprechpartner(?:in)?|kunde|kundin|patient(?:in)?|mitarbeiter(?:in)?|klient(?:in)?|mieter(?:in)?|full name|contact)[ \t]*:[ \t]*([^\n\r]{2,50})$").captures_iter(text) {
        let g = cap.get(1).unwrap();
        let v = g.as_str().trim_end();
        if !v.contains('@') && digit_count(v) == 0 {
            push(c, g.start(), g.start() + v.len());
        }
    }

    // Vorname + Nachname (Vornamensliste)
    for m in rx!(r"\b[A-ZÄÖÜ][\p{Ll}]+(?:-[A-ZÄÖÜ][\p{Ll}]+)? [A-ZÄÖÜ][\p{Ll}]+(?:-[A-ZÄÖÜ][\p{Ll}]+)?\b").find_iter(text) {
        let mut parts = m.as_str().split(' ');
        let f = parts.next().unwrap_or("");
        let l = parts.next().unwrap_or("");
        if is_first_name(f) && !is_stop(l) {
            push(c, m.start(), m.end());
        }
    }

    // Tabellen und Listen von Personen
    table_and_list_names(text, c);

    // Namen aus E-Mail-Adressen (anna.muster@…)
    if !email_parts.is_empty() {
        for p in email_parts {
            if p.chars().count() < 3 || is_stop(p) {
                continue;
            }
            if let Ok(r) = Regex::new(&format!(r"\b{}\b", regex::escape(p))) {
                for m in r.find_iter(text) {
                    push(c, m.start(), m.end());
                }
            }
        }
        // Benachbarte Namensteile zu vollem Namen zusammenziehen
    }
}

/// Zelle einer Tabellenzeile (Tab oder mindestens zwei Leerzeichen trennen Spalten)
fn cells(line: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut start = 0;
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let sep_len = if bytes[i] == b'\t' {
            1
        } else if bytes[i] == b' ' && i + 1 < bytes.len() && bytes[i + 1] == b' ' {
            let mut j = i;
            while j < bytes.len() && (bytes[j] == b' ' || bytes[j] == b'\t') {
                j += 1;
            }
            j - i
        } else {
            0
        };
        if sep_len > 0 {
            out.push((start, &line[start..i]));
            i += sep_len;
            while i < bytes.len() && bytes[i] == b'\t' {
                i += 1;
            }
            start = i;
        } else {
            i += 1;
        }
    }
    out.push((start, &line[start..]));
    out.into_iter()
        .map(|(o, c)| {
            let lead = c.len() - c.trim_start().len();
            (o + lead, c.trim())
        })
        .collect()
}

/// Sieht aus wie "Vorname Nachname" (2–3 grossgeschriebene Wörter, keine Ziffern, keine Füllwörter)
fn name_shaped(cell: &str) -> bool {
    let words: Vec<&str> = cell.split_whitespace().collect();
    (2..=3).contains(&words.len())
        && words.iter().all(|w| is_cap_word(w) && !is_stop(w))
        && cell.chars().count() <= 50
}

const NAME_HEADERS: &[&str] = &[
    "person", "personen", "name", "namen", "vorname", "nachname", "vor- und nachname", "teilnehmer", "teilnehmerin", "teilnehmende",
    "kunde", "kundin", "kunden", "mitglied", "mitglieder", "kontakt", "kontaktperson", "ansprechpartner", "ansprechpartnerin",
    "mitarbeiter", "mitarbeiterin", "mitarbeitende", "empfänger", "absender", "benutzer", "user", "member", "owner", "full name",
    "patient", "patientin", "schüler", "schülerin", "mieter", "mieterin", "verantwortlich", "zuständig", "inhaber", "gast", "gäste",
];

/// Überschriften, die nicht nur Personen meinen ("Name" eines Kraftwerks, "Owner" einer Firma …)
const WEAK_NAME_HEADERS: &[&str] = &["name", "namen", "user", "member", "owner", "benutzer", "verantwortlich", "zuständig", "inhaber"];

fn table_and_list_names(text: &str, c: &mut Vec<Span>) {
    let mut lines: Vec<(usize, &str)> = Vec::new();
    let mut off = 0;
    for l in text.split('\n') {
        lines.push((off, l.trim_end_matches('\r')));
        off += l.len() + 1;
    }

    // 1) Spalte mit Überschrift "Person", "Name" … → Zellen darunter sind Namen.
    // Mehrdeutige Überschriften wie "Name" (auch Produkt-, Orts- oder Kraftwerksnamen)
    // zählen nur, wenn die Spalte wirklich nach Personen aussieht.
    struct Block {
        cols: Vec<(usize, bool)>,
        cells: Vec<(usize, usize, usize, bool)>, // Spalte, Start, Ende, bekannter Vorname
    }
    let flush_block = |b: &mut Block, c: &mut Vec<Span>| {
        for &(col, strong) in &b.cols {
            let mine: Vec<&(usize, usize, usize, bool)> = b.cells.iter().filter(|x| x.0 == col).collect();
            let hits = mine.iter().filter(|x| x.3).count();
            if strong || (hits >= 1 && hits * 3 >= mine.len()) {
                for x in mine {
                    c.push(Span { start: x.1, end: x.2, kind: Kind::Name });
                }
            }
        }
        b.cols.clear();
        b.cells.clear();
    };
    let mut block = Block { cols: Vec::new(), cells: Vec::new() };
    for (lo, line) in &lines {
        let cs = cells(line);
        if line.trim().is_empty() {
            flush_block(&mut block, c);
            continue;
        }
        let header_cols: Vec<(usize, bool)> = cs
            .iter()
            .enumerate()
            .filter_map(|(i, (_, t))| {
                let t = t.trim_end_matches(':');
                if !NAME_HEADERS.iter().any(|h| t.eq_ignore_ascii_case(h)) {
                    return None;
                }
                Some((i, !WEAK_NAME_HEADERS.iter().any(|h| t.eq_ignore_ascii_case(h))))
            })
            .collect();
        if !header_cols.is_empty() && cs.iter().all(|(_, t)| digit_count(t) == 0) {
            flush_block(&mut block, c);
            block.cols = header_cols;
            continue;
        }
        for &(col, _) in &block.cols {
            if let Some((co, cell)) = cs.get(col) {
                let words = cell.split_whitespace().count();
                if (1..=4).contains(&words) && digit_count(cell) == 0 && !cell.contains('@') && cell.chars().next().is_some_and(|ch| ch.is_uppercase()) {
                    let known = cell.split_whitespace().any(|w| is_first_name(w.trim_end_matches(',')));
                    block.cells.push((col, lo + co, lo + co + cell.len(), known));
                }
            }
        }
    }
    flush_block(&mut block, c);

    // 2) Mehrere Zeilen hintereinander, die mit "Vorname Nachname" beginnen
    // (start, end, Vorname bekannt, Tabellenzeile mit weiteren Werten)
    let mut run: Vec<(usize, usize, bool, bool)> = Vec::new();
    let flush = |run: &mut Vec<(usize, usize, bool, bool)>, c: &mut Vec<Span>| {
        let hits = run.iter().filter(|r| r.2).count();
        let rows = run.iter().filter(|r| r.3).count();
        // Reine Zeilenliste: mindestens die Hälfte mit bekanntem Vornamen.
        // Tabellenzeilen (Name + Datum/Wert): ab 2 Zeilen mit einem bekannten Vornamen oder ab 3 Zeilen.
        // Ohne bekannten Vornamen nur, wenn sich die Werte kaum wiederholen (Personen stehen
        // einmal pro Zeile, Länder wie "United States" dagegen in vielen Zeilen hintereinander).
        let mut distinct: Vec<&str> = run.iter().map(|r| &text[r.0..r.1]).collect();
        distinct.sort();
        distinct.dedup();
        let varied = distinct.len() * 4 >= run.len() * 3;
        let accept = run.len() >= 2 && (hits * 2 >= run.len() || (rows * 2 >= run.len() && (hits >= 1 || (run.len() >= 3 && varied))));
        if accept {
            for (s, e, _, _) in run.iter() {
                c.push(Span { start: *s, end: *e, kind: Kind::Name });
            }
        }
        run.clear();
    };
    for (lo, line) in &lines {
        let cs = cells(line);
        let first = cs.first().map(|(o, t)| (*o, *t));
        // Erste Zelle; bei Fliesstext nur, wenn danach nichts Satzartiges folgt
        let has_more = cs.len() >= 2;
        let candidate = first.and_then(|(o, t)| {
            if name_shaped(t) {
                return Some((o, t, has_more));
            }
            // "Timo Muster 01.12.2026" (eine Leerstelle vor Datum/Zahl)
            let w: Vec<&str> = t.split_whitespace().collect();
            if w.len() >= 3 && w.last().is_some_and(|x| digit_count(x) > 0) {
                let head = w[..w.len() - 1].join(" ");
                if name_shaped(&head) && t.starts_with(&head) {
                    return Some((o, &t[..head.len()], true));
                }
            }
            None
        });
        match candidate {
            Some((o, t, row)) => {
                let known = t.split_whitespace().next().is_some_and(is_first_name);
                run.push((lo + o, lo + o + t.len(), known, row));
            }
            None => flush(&mut run, c),
        }
    }
    flush(&mut run, c);
}

/// Gefundene volle Namen überall im selben Text ersetzen.
fn propagate_names(text: &str, c: &mut Vec<Span>) {
    let mut values: Vec<String> = c
        .iter()
        .filter(|s| s.kind == Kind::Name)
        .map(|s| text[s.start..s.end].to_string())
        .filter(|v| v.split_whitespace().count() >= 2)
        .collect();
    values.sort();
    values.dedup();
    for v in values {
        if let Ok(r) = Regex::new(&format!(r"\b{}\b", regex::escape(&v))) {
            for m in r.find_iter(text) {
                c.push(Span { start: m.start(), end: m.end(), kind: Kind::Name });
            }
        }
    }
}

/// Überlappungen auflösen: längere bzw. wichtigere Treffer gewinnen; benachbarte Namen verbinden.
fn resolve(mut c: Vec<Span>) -> Vec<Span> {
    c.sort_by(|a, b| {
        let la = a.end - a.start;
        let lb = b.end - b.start;
        b.kind.priority().cmp(&a.kind.priority()).then(lb.cmp(&la)).then(a.start.cmp(&b.start))
    });
    let mut kept: Vec<Span> = Vec::new();
    for s in c {
        let overlaps: Vec<usize> = kept
            .iter()
            .enumerate()
            .filter(|(_, k)| s.start < k.end && k.start < s.end)
            .map(|(i, _)| i)
            .collect();
        if overlaps.is_empty() {
            kept.push(s);
        } else if s.kind == Kind::Name && overlaps.iter().all(|i| kept[*i].kind == Kind::Name) {
            // Namen: zur Vereinigung zusammenführen (z. B. "Anna" + "Anna Muster")
            let mut st = s.start;
            let mut en = s.end;
            for i in &overlaps {
                st = st.min(kept[*i].start);
                en = en.max(kept[*i].end);
            }
            let mut idx = overlaps.clone();
            idx.sort_unstable_by(|a, b| b.cmp(a));
            for i in idx {
                kept.remove(i);
            }
            kept.push(Span { start: st, end: en, kind: Kind::Name });
        }
    }
    kept.sort_by_key(|s| s.start);
    kept
}

/// Benachbarte Namensteile ("Anna" "Muster" durch ein Leerzeichen getrennt) verbinden.
pub fn merge_adjacent_names(text: &str, spans: Vec<Span>) -> Vec<Span> {
    let mut out: Vec<Span> = Vec::new();
    for s in spans {
        if let Some(last) = out.last_mut() {
            if last.kind == Kind::Name && s.kind == Kind::Name && s.start == last.end + 1 && &text[last.end..s.start] == " " {
                last.end = s.end;
                continue;
            }
        }
        out.push(s);
    }
    out
}
