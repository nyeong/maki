mod lsp;
mod parser;

use std::{
    env, fs,
    io::{self, Write},
    path::Path,
    process::ExitCode,
};

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    let result: Result<(), Box<dyn std::error::Error + Send + Sync>> =
        match (args.next(), args.next(), args.next()) {
            (Some(command), Some(file), None) if command == "compile" => {
                compile(Path::new(&file)).map_err(Into::into)
            }
            (Some(command), None, None) if command == "--version" => {
                println!("maki {}", env!("CARGO_PKG_VERSION"));
                Ok(())
            }
            (Some(command), None, None) if command == "lsp" => lsp::run(),
            _ => {
                eprintln!("Usage: maki compile <file>\n       maki lsp\n       maki --version");
                return ExitCode::FAILURE;
            }
        };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("maki: {error}");
            ExitCode::FAILURE
        }
    }
}

fn compile(path: &Path) -> io::Result<()> {
    let source = fs::read_to_string(path)
        .map_err(|error| io::Error::new(error.kind(), format!("{}: {error}", path.display())))?;
    let document = parser::parse(&source)?;
    let mut stdout = io::stdout().lock();

    serde_json::to_writer_pretty(&mut stdout, &document)?;
    writeln!(stdout)?;
    stdout.flush()
}
