//! Regression harness: load the /Length chain PDF and report the error.
//! Unpatched lopdf aborts here (stack overflow); patched returns a depth error.
fn main() {
    let path = std::env::args().nth(1).expect("path");
    let bytes = std::fs::read(path).expect("read");
    match lopdf::Document::load_mem(&bytes) {
        Ok(_) => println!("OK"),
        Err(error) => println!("ERR: {error}"),
    }
}
