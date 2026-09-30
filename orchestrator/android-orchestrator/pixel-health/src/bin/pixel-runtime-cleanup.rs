#[path = "../runtime_cleanup.rs"]
mod runtime_cleanup;
#[path = "../ticket_lifecycle.rs"]
mod ticket_lifecycle;

fn main() {
    let code = match std::env::args().nth(1).as_deref() {
        Some(
            mode @ ("pixel-ticket-start.sh" | "pixel-ticket-stop.sh" | "pixel-ticket-health.sh"),
        ) => ticket_lifecycle::main(mode),
        _ => runtime_cleanup::main(),
    };
    std::process::exit(code);
}
