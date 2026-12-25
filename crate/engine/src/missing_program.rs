use std::ffi::OsStr;

use verdict::Breakage;
use workspace::ShellState;

use crate::check_run::CheckRun;
use crate::program_path::{ProgramFound, ProgramSearch};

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
	let name = name_list.join(", ");
	Breakage {
		help: Some(program_help(&run.opened.workspace.shell, &name)),
		message: format!("{name} not found"),
		missing_program: Some(name),
	}
}

pub(crate) fn program_help(shell: &ShellState, name: &str) -> String {
	match shell {
		ShellState::Failed(_) | ShellState::Ready(_) => format!("add {name} to the dev shell"),
		ShellState::None => format!("install {name}"),
	}
}
