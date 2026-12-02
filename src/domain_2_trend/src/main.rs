//! The deployable worker CLI is not implemented yet. This binary exists only to
//! keep the domain crate buildable; do not use it to run a live pipeline.
fn main() {
    eprintln!("Lolth worker CLI is not implemented; use the library contracts and do not run live.");
    std::process::exit(2);
}
