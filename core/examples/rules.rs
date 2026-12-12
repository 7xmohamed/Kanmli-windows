//! Dev tool: print the transliteration rules the engine resolves for Latin chunks.
//! cargo run --release --example rules -- ../models/type3arabi.dat MAG a:M l:I dd:I s:I
use t3a_engine::dialect::{fixed_profile, Dialect};
use t3a_engine::seed::{POS_F, POS_I, POS_M};
use t3a_engine::Engine;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let file = t3a_data::DataFile::open(&a[0]).expect("model");
    let file: &'static t3a_data::DataFile = Box::leak(Box::new(file));
    let engine = Engine::new(file.view().expect("view")).expect("engine");
    let d = Dialect::parse(&a[1]).expect("dialect");
    for spec in &a[2..] {
        let (chunk, pos) = spec.split_once(':').unwrap_or((spec, "M"));
        let p = pos.chars().fold(0, |m, c| m | match c { 'I' => POS_I, 'M' => POS_M, _ => POS_F });
        let latin: Vec<char> = chunk.chars().map(|c| t3a_engine::normalize::emphatic_symbol(c).unwrap_or(c)).collect();
        let mut eff = engine.seed().effective(&latin, p, &fixed_profile(d));
        eff.sort_by(|x, y| y.lp.total_cmp(&x.lp));
        let s: Vec<String> = eff.iter().take(8)
            .map(|r| format!("{}{} {:.2}", t3a_engine::alphabet::decode(&r.arabic), if r.flags & 8 != 0 { "(ART)" } else { "" }, r.lp.exp()))
            .collect();
        println!("{chunk}:{pos} [{}] {}", if engine.seed().has_chunk(&latin) { "rules" } else { "none" }, s.join(" · "));
    }
}
