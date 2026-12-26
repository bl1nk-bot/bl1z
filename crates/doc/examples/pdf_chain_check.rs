//!/ Run a PDF through PdfAdapter::read_bytes and report OK/ERR.
use doc::converter::PdfAdapter;
use std::io::Read;

fn main() {
    let mut bytes = Vec::new();
    std::io::stdin()
        .read_to_end(&mut bytes)
        .expect("read stdin");
    match PdfAdapter::read_bytes(&bytes) {
        Ok(_) => println!("OK"),
        Err(error) => println!("ERR: {error}"),
    }
}
