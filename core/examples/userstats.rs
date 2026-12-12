//! Dev check: open a learning folder the way the input method does and print counts only (no words).
//! cargo run --release --example userstats -- <folder>
use kanmli_core::*;
use std::ffi::{CStr, CString};
fn main() {
    let dir = std::env::args().nth(1).expect("folder");
    let model = CString::new(format!("{}/../models/type3arabi.dat", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let d = CString::new(dir).unwrap();
    unsafe {
        let kn = kanmli_open(model.as_ptr(), d.as_ptr());
        assert!(!kn.is_null(), "could not open");
        let r = CStr::from_ptr(kanmli_recent(kn, 100000)).to_str().unwrap().to_string();
        let n = r.matches("\"latin\":").count();
        let raw = r.matches("\"raw\":true").count();
        println!("learned choices: {n} (of which keep-Latin: {raw})");
        kanmli_close(kn);
    }
}
