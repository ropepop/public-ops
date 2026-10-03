fn main() {
    if let Err(error) = satiksme_catalog::catalog_import::run() {
        eprintln!("{error:#}");
        std::process::exit(1);
    }
}
