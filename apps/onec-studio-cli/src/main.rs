//! `1C_Studio_cli`: every 1C_Studio command from the terminal, one file.
fn main() {
    std::process::exit(onec_studio_cli::run(std::env::args_os().collect()));
}
