use std::process::ExitCode;

const HELP: &str = "\
sic — local-first developer workspace

Usage: sic [--version]

Commands are added as milestones land. See docs/PLAN.md.
";

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        None | Some("--version") | Some("-V") => {
            println!("sic {}", app_core::VERSION);
            ExitCode::SUCCESS
        }
        Some("--help") | Some("-h") => {
            print!("{HELP}");
            ExitCode::SUCCESS
        }
        Some(other) => {
            eprintln!("sic: unknown argument {other:?}\n\n{HELP}");
            ExitCode::from(2)
        }
    }
}
