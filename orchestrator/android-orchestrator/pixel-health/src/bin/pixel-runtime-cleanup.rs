#[path = "../runtime_cleanup.rs"]
mod runtime_cleanup;

fn main() {
    std::process::exit(runtime_cleanup::main());
}
