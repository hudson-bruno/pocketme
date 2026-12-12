//! Puts the simulator's sample card (`boards/desktop/card`, made by
//! `boards/desktop/tools/make_sample_card.py`) into the program: a
//! browser has no SD card and no folder to read, so the card's files are
//! compiled in. Writes `$OUT_DIR/card_files.rs`: every file's card path
//! and its bytes, sorted by path.

use std::path::{Path, PathBuf};

fn walk(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", dir.display()))
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            walk(root, &p, out);
        } else {
            let rel = p.strip_prefix(root).unwrap();
            let card: Vec<_> = rel.iter().map(|s| s.to_str().unwrap()).collect();
            out.push((format!("/{}", card.join("/")), p.clone()));
        }
    }
}

fn main() {
    let here = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let card = here
        .join("../desktop/card")
        .canonicalize()
        .expect("boards/desktop/card");
    println!("cargo:rerun-if-changed={}", card.display());
    let mut files = Vec::new();
    walk(&card, &card, &mut files);
    files.sort();
    let mut src = String::from(
        "/// Every file on the sample card: its card path and its bytes, sorted by path.\n\
         pub static FILES: &[(&str, &[u8])] = &[\n",
    );
    for (path, pc) in &files {
        src.push_str(&format!(
            "    ({path:?}, include_bytes!({:?})),\n",
            pc.display().to_string()
        ));
    }
    src.push_str("];\n");
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("card_files.rs");
    std::fs::write(out, src).unwrap();
}
