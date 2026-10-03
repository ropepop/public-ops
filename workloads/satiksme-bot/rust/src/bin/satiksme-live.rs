fn main() {
    if let Err(error) = satiksme_catalog::live::run() {
        eprintln!("{error:#}");
        std::process::exit(1);
    }
}
