//! Moves programs to a changed word table: `lang0-words NEW_TABLE [--check] FILES...` (see `lang0::rename`, `scripts/كلمات.py`).

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    std::process::exit(lang0::rename::main(&args));
}
