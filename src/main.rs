use std::process::ExitCode;

fn main() -> ExitCode {
    ExitCode::from(pr_verification_report::cli::main(std::env::args_os().skip(1)))
}
