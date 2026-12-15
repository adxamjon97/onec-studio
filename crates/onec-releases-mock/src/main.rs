//! Runs the mock site for manual checks and screenshots: `onec-loader-mock [addr]`.
fn main() {
    let addr = std::env::args().nth(1).unwrap_or_else(|| "127.0.0.1:8099".into());
    let s = onec_releases_mock::Server::start_on(&addr);
    println!("{} (user {}, password {})", s.base, onec_releases_mock::USER, onec_releases_mock::PASSWORD);
    loop {
        std::thread::park();
    }
}
