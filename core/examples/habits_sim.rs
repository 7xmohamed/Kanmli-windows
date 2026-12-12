//! Dev experiment: does learning spelling habits from corrections on one half of a list raise
//! first-choice accuracy on the other half? (The automated version is the `habits_generalise` test.)
//! cargo run --release --example habits_sim -- <darija.tsv> <standard.tsv>
use kanmli_core::*;
use std::ffi::{CStr, CString};

fn rows(path: &str) -> Vec<(String, Vec<String>)> {
    std::fs::read_to_string(path).unwrap().lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with("latin\t"))
        .filter_map(|l| { let c: Vec<&str> = l.split('\t').collect(); (c.len() >= 2).then(|| (c[0].to_string(), c[1].split('|').map(|s| s.to_string()).collect())) })
        .collect()
}
fn strip(s: &str) -> String { s.chars().filter(|c| !('\u{064B}'..='\u{0652}').contains(c)).collect() }
fn items(j: &str) -> Vec<String> { j.split("{\"t\":\"").skip(1).map(|p| p.split('"').next().unwrap().to_string()).collect() }
unsafe fn s(p: *const std::ffi::c_char) -> String { CStr::from_ptr(p).to_str().unwrap().to_string() }

unsafe fn top1(kn: *mut Kanmli, rows: &[(String, Vec<String>)]) -> usize {
    let mut ok = 0;
    for (l, exp) in rows {
        kanmli_reset(kn);
        let mut j = String::new();
        for ch in l.chars() { j = s(kanmli_push(kn, ch as u32)); }
        let it = items(&j);
        if it.first().map(|t| exp.iter().any(|e| strip(e) == strip(t))).unwrap_or(false) { ok += 1; }
        kanmli_reset(kn);
        kanmli_clear_context(kn);
    }
    ok
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let model = CString::new(format!("{}/../models/type3arabi.dat", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let dar = rows(&a[1]);
    let msa = rows(&a[2]);
    for (name, train_parity) in [("train even, test odd", 0), ("train odd, test even", 1)] {
        let dir = std::env::temp_dir().join(format!("kanmli-sim-{}-{}", std::process::id(), train_parity));
        let _ = std::fs::remove_dir_all(&dir);
        let d = CString::new(dir.to_str().unwrap()).unwrap();
        unsafe {
            let kn = kanmli_open(model.as_ptr(), d.as_ptr());
            let train: Vec<_> = dar.iter().enumerate().filter(|(i, _)| i % 2 == train_parity).map(|(_, r)| r.clone()).collect();
            let test: Vec<_> = dar.iter().enumerate().filter(|(i, _)| i % 2 != train_parity).map(|(_, r)| r.clone()).collect();
            let before = (top1(kn, &test), { kanmli_set_dialect(kn, KANMLI_DARIJA); top1(kn, &msa) }, { kanmli_set_dialect(kn, KANMLI_STANDARD); let x = top1(kn, &msa); kanmli_set_dialect(kn, KANMLI_DARIJA); x });
            let (mut picks, mut corrections) = (0, 0);
            for (l, exp) in &train {
                let mut j = String::new();
                for ch in l.chars() { j = s(kanmli_push(kn, ch as u32)); }
                let it = items(&j);
                let hit = it.iter().position(|t| exp.iter().any(|e| strip(e) == strip(t)));
                match hit {
                    Some(0) => { kanmli_commit(kn, 0, KANMLI_SPACE); }
                    Some(i) if i + 1 < it.len() => { kanmli_commit(kn, i as u32, KANMLI_PICK); picks += 1; }
                    _ => {
                        let c = s(kanmli_commit(kn, 0, KANMLI_SPACE));
                        let key = c.split("\"key\":\"").nth(1).unwrap().split('"').next().unwrap().to_string();
                        let k = CString::new(key).unwrap();
                        let w = CString::new(it[0].clone()).unwrap();
                        let f = CString::new(exp[0].clone()).unwrap();
                        if kanmli_correct(kn, k.as_ptr(), w.as_ptr(), f.as_ptr()) { corrections += 1; }
                    }
                }
            }
            let after = (top1(kn, &test), top1(kn, &msa), { kanmli_set_dialect(kn, KANMLI_STANDARD); let x = top1(kn, &msa); kanmli_set_dialect(kn, KANMLI_DARIJA); x });
            println!("{name}: {picks} picks, {corrections} corrections; other half {} -> {} / {}; standard (Darija) {} -> {}; standard (Standard) {} -> {} / {}",
                before.0, after.0, test.len(), before.1, after.1, before.2, after.2, msa.len());
            kanmli_close(kn);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
