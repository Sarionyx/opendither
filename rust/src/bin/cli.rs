//! `opendither-cli`: the command line version (a console program, unlike the windowed app).
fn main() {
    std::process::exit(opendither::cli::run(std::env::args().skip(1).collect()));
}
