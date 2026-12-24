//! Typed Rust API over `Kanmli` (same behavior as the C ABI in `lib.rs`).
//!
//! The Windows TSF keyboard links `kanmli-core` as a Rust crate and uses these functions instead of
//! parsing the C API's JSON strings. Everything here is a thin view over the same state.

/// One candidate shown in the popup (`kind` is `Debug` of `CandidateKind`, e.g. `"Word"`,
/// `"RawLatin"`, `"Number"`, `"Joiner"`, `"Letter"`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub text: String,
    pub kind: String,
}

/// The candidate list for the word being typed. `items` is empty when nothing is typed; the
/// raw-Latin candidate is always the last item.
#[derive(Clone, Debug, Default)]
pub struct CandidateList {
    pub raw: String,
    pub key: String,
    /// Engine dialect code (`MAG`, `MSA`, …), including when `KANMLI_AUTO` guessed it.
    pub dialect: String,
    pub accepted: bool,
    pub sel: usize,
    pub items: Vec<Candidate>,
}

impl CandidateList {
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
    /// Arabic/number candidates (the raw-Latin item is excluded).
    pub fn choice_count(&self) -> usize {
        self.items.len().saturating_sub(1)
    }
    pub fn raw_latin_index(&self) -> usize {
        self.items.len().saturating_sub(1)
    }
}

/// Result of committing a candidate (`kanmli_commit`).
#[derive(Clone, Debug, Default)]
pub struct CommitInfo {
    pub t: String,
    pub space: bool,
    pub latin: String,
    pub key: String,
    pub rank: usize,
    pub arabic: bool,
    /// Plain Space on the first word: a weak vote that a correction can cancel.
    pub weak: bool,
    pub kind: String,
}

/// One entry of `kanmli_recent`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LearnedItem {
    pub latin: String,
    pub word: String,
    pub raw: bool,
}

/// Result of a writing-profile operation.
#[derive(Clone, Debug, Default)]
pub struct ProfileResult {
    pub ok: bool,
    pub error: String,
    pub name: String,
    pub entries: usize,
    pub chosen: usize,
    pub own: usize,
    pub often: usize,
    pub rejected: usize,
    pub latin: usize,
    pub skipped: usize,
}

/// The base writing profile under personal learning.
#[derive(Clone, Debug, Default)]
pub struct BaseInfo {
    pub name: String,
    pub entries: usize,
    /// `"none"`, `"own"` or `"bundled"`.
    pub source: String,
}

impl BaseInfo {
    pub fn is_active(&self) -> bool {
        self.source != "none" && self.entries > 0
    }
}

/// Counts of the default word list.
#[derive(Clone, Copy, Debug, Default)]
pub struct DefaultWordsInfo {
    pub words: usize,
    pub names: usize,
}

/// Per-day score totals.
#[derive(Clone, Copy, Debug, Default)]
pub struct ScoreTotals {
    pub committed: usize,
    pub kept: usize,
    pub picked: usize,
    pub corrected: usize,
}

impl CandidateList {
    pub fn to_json(&self) -> String {
        let mut out = String::from("{\"raw\":");
        crate::json_str(&mut out, &self.raw);
        out.push_str(",\"key\":");
        crate::json_str(&mut out, &self.key);
        out.push_str(",\"dialect\":");
        crate::json_str(&mut out, &self.dialect);
        out.push_str(&format!(
            ",\"accepted\":{},\"sel\":{},\"items\":[",
            self.accepted,
            self.sel.min(self.items.len().saturating_sub(1))
        ));
        for (i, c) in self.items.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str("{\"t\":");
            crate::json_str(&mut out, &c.text);
            out.push_str(",\"k\":");
            crate::json_str(&mut out, &c.kind);
            out.push('}');
        }
        out.push_str("]}");
        out
    }
}

impl CommitInfo {
    pub fn to_json(&self) -> String {
        let mut out = String::from("{\"t\":");
        crate::json_str(&mut out, &self.t);
        out.push_str(&format!(",\"space\":{},\"latin\":", self.space));
        crate::json_str(&mut out, &self.latin);
        out.push_str(",\"key\":");
        crate::json_str(&mut out, &self.key);
        out.push_str(&format!(
            ",\"rank\":{},\"arabic\":{},\"weak\":{},\"kind\":",
            self.rank, self.arabic, self.weak
        ));
        crate::json_str(&mut out, &self.kind);
        out.push('}');
        out
    }
}

/// Minimal JSON helpers for the small fixed shapes returned by the C API. Used by the typed
/// wrappers for profiles/score/recent; never parses arbitrary user text.
fn after<'a>(json: &'a str, key: &str) -> Option<&'a str> {
    let pat = format!("\"{key}\":");
    let i = json.find(&pat)? + pat.len();
    Some(&json[i..])
}

fn string_field(json: &str, key: &str) -> String {
    let Some(rest) = after(json, key) else {
        return String::new();
    };
    let rest = rest.trim_start();
    let Some(body) = rest.strip_prefix('"') else {
        return String::new();
    };
    let mut out = String::new();
    let mut chars = body.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => break,
            '\\' => match chars.next() {
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some('u') => {
                    let hex: String = chars.by_ref().take(4).collect();
                    if let Ok(v) = u32::from_str_radix(&hex, 16) {
                        if let Some(ch) = char::from_u32(v) {
                            out.push(ch);
                        }
                    }
                }
                Some(other) => out.push(other),
                None => break,
            },
            other => out.push(other),
        }
    }
    out
}

fn num_field(json: &str, key: &str) -> usize {
    let Some(rest) = after(json, key) else {
        return 0;
    };
    let s = rest.trim_start();
    let end = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
    s[..end].parse().unwrap_or(0)
}

fn bool_field(json: &str, key: &str) -> bool {
    after(json, key)
        .is_some_and(|s| s.trim_start().starts_with("true"))
}

impl ProfileResult {
    pub fn from_json(json: &str) -> Self {
        Self {
            ok: bool_field(json, "ok"),
            error: string_field(json, "error"),
            name: string_field(json, "name"),
            entries: num_field(json, "entries"),
            chosen: num_field(json, "chosen"),
            own: num_field(json, "own"),
            often: num_field(json, "often"),
            rejected: num_field(json, "rejected"),
            latin: num_field(json, "latin"),
            skipped: num_field(json, "skipped"),
        }
    }
}

impl BaseInfo {
    pub fn from_json(json: &str) -> Self {
        Self {
            name: string_field(json, "name"),
            entries: num_field(json, "entries"),
            source: string_field(json, "source"),
        }
    }
}

impl DefaultWordsInfo {
    pub fn from_json(json: &str) -> Self {
        Self {
            words: num_field(json, "words"),
            names: num_field(json, "names"),
        }
    }
}

impl ScoreTotals {
    pub fn from_json(json: &str) -> Self {
        Self {
            committed: num_field(json, "committed"),
            kept: num_field(json, "kept"),
            picked: num_field(json, "picked"),
            corrected: num_field(json, "corrected"),
        }
    }
}

/// `kanmli_recent`'s JSON is an array of `{"latin":…,"word":…,"raw":…}` objects.
pub fn parse_recent(json: &str, n: usize) -> Vec<LearnedItem> {
    let mut out = Vec::new();
    for part in json.split("{\"latin\":").skip(1).take(n) {
        let prefixed = format!("\"latin\":{part}");
        out.push(LearnedItem {
            latin: string_field(&prefixed, "latin"),
            word: string_field(part, "word"),
            raw: bool_field(part, "raw"),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_and_score_json() {
        let p = ProfileResult::from_json(
            r#"{"ok":true,"error":"","name":"My writing","entries":3,"chosen":2,"own":1,"often":0,"rejected":1,"latin":0,"skipped":0}"#,
        );
        assert!(p.ok);
        assert_eq!(p.name, "My writing");
        assert_eq!(p.entries, 3);
        assert_eq!(p.own, 1);
        let s = ScoreTotals::from_json(r#"{"committed":12,"kept":9,"picked":2,"corrected":1}"#);
        assert_eq!((s.committed, s.kept, s.picked, s.corrected), (12, 9, 2, 1));
        assert_eq!(BaseInfo::from_json(r#"{"name":"","entries":0,"source":"none"}"#).source, "none");
    }

    #[test]
    fn recent_json_round_trip() {
        let j = r#"[{"latin":"wach","word":"واش","raw":false},{"latin":"OK","word":"","raw":true}]"#;
        let items = parse_recent(j, 20);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].latin, "wach");
        assert_eq!(items[0].word, "واش");
        assert!(!items[0].raw);
        assert!(items[1].raw);
    }

    #[test]
    fn candidate_list_json_round_trip() {
        let list = CandidateList {
            raw: "salam".into(),
            key: "salam".into(),
            dialect: "MAG".into(),
            accepted: true,
            sel: 0,
            items: vec![
                Candidate { text: "سلام".into(), kind: "Word".into() },
                Candidate { text: "salam".into(), kind: "RawLatin".into() },
            ],
        };
        let json = list.to_json();
        assert!(json.contains("\"dialect\":\"MAG\""));
        assert!(json.contains("\"t\":\"سلام\""));
        assert_eq!(list.choice_count(), 1);
        assert_eq!(list.raw_latin_index(), 1);
    }
}
