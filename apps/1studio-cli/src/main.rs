//! `1studio-cli`: every 1studio command from the terminal, one file.
fn main() {
    std::process::exit(onestudio_cli::run(std::env::args_os().collect()));
}
