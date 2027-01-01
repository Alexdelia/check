use std::ffi::OsStr;

use environment::program_origin;
use verdict::Breakage;
use workspace::ShellState;

use crate::check_run::CheckRun;
use crate::program_path::{ProgramFound, ProgramSearch};

const NAME_SEPARATOR: &str = ", ";
const REASON_WORD_LIST: [&str; 2] = ["error", "warn"];

pub(crate) fn missing_breakage(run: &CheckRun<'_>, name_list: &[String]) -> Breakage {
	if let [name] = name_list
		&& let ProgramFound::NotExecutable(path) = (ProgramSearch {
			directory: &run.opened.workspace.root,
			name: OsStr::new(name),
			search_path: run.host.caller.variable("PATH"),
		})
		.found()
	{
		return Breakage {
			help: Some(format!("chmod +x {path}", path = path.display())),
			message: format!("{name} is not executable"),
			missing_program: None,
		};
	}
	let name = name_list.join(NAME_SEPARATOR);
	Breakage {
		help: Some(program_help(&run.opened.workspace.shell, &name)),
		message: format!("{name} not found"),
		missing_program: Some(name),
	}
}

pub(crate) fn program_help(shell: &ShellState, name: &str) -> String {
	match shell {
		ShellState::Absent(absent) => format!(
			"install {program}, or install {name}",
			program = absent.program
		),
		ShellState::Failed(_) => format!("add {name} to the dev shell"),
		ShellState::Ready(env) => said_reason(&env.said).map_or_else(
			|| format!("add {name} to the dev shell"),
			|reason| format!("add {name} to the dev shell, which said: {reason}"),
		),
		ShellState::None => {
			let step_list: Vec<String> = name.split(NAME_SEPARATOR).map(install_step).collect();
			step_list.join("; ")
		}
	}
}

fn install_step(name: &str) -> String {
	program_origin(name).map_or_else(
		|| format!("install {name}"),
		|origin| format!("install {name}: {origin}"),
	)
}

fn said_reason(said: &str) -> Option<&str> {
	said.lines().map(str::trim).find(|line| {
		let lower = line.to_lowercase();
		REASON_WORD_LIST.iter().any(|word| lower.contains(word))
	})
}
