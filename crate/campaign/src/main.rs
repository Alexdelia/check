use std::env::args_os;
use std::process::ExitCode;

fn main() -> ExitCode {
	campaign::main_entry(args_os())
}
