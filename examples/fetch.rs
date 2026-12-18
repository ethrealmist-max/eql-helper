use eql_quest_finder::{Fetch, HttpFetch};
fn main() {
    let f = HttpFetch::new();
    for u in std::env::args().skip(1) {
        let t = std::time::Instant::now();
        match f.get(&u) {
            Ok(s) => println!("OK {} bytes in {:.1}s", s.len(), t.elapsed().as_secs_f32()),
            Err(e) => println!("ERR {e} after {:.1}s", t.elapsed().as_secs_f32()),
        }
    }
}
