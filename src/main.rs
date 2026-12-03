use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut stdout = std::io::stdout();
    let mut stderr = std::io::stderr();
    let code = api_hallucination_check::run_cli(&args, &mut stdout, &mut stderr);
    ExitCode::from(code)
}
