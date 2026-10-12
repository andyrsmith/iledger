mod commands;

use std::env;
use std::process::ExitCode;

const VERSION: &str = env!("CARGO_PKG_VERSION");
const PROG: &str = "investment-tracker";

fn print_help() {
    println!(
        "usage: {PROG} [-h] [--version] <command>\n\
         \n\
         Investment Tracker CLI\n\
         \n\
         options:\n  \
           -h, --help     show this help message and exit\n  \
           --version, -v  show program's version number and exit\n\
         \n\
         commands:\n  \
           print-investments  Print the investments in a tabular format."
    );
}

fn main() -> ExitCode {
    let mut args = env::args().skip(1);

    match args.next().as_deref() {
        Some("--version") | Some("-v") => {
            println!("{PROG} {VERSION}");
            ExitCode::SUCCESS
        }
        Some("-h") | Some("--help") | None => {
            print_help();
            ExitCode::SUCCESS
        }
        Some("print-investments") => match commands::handle_print() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("{PROG}: error: {e}");
                ExitCode::FAILURE
            }
        },
        Some(other) => {
            eprintln!("{PROG}: error: unknown command '{other}'");
            eprintln!("Try '{PROG} --help' for more information.");
            ExitCode::from(2)
        }
    }
}
