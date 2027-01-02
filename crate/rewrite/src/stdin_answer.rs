use std::os::unix::ffi::OsStrExt as _;

use capture::Captured;

use crate::command_line::program;
use crate::difference::is_blank;
use crate::judged_file::JudgedFile;
use crate::tool_run::ToolRun;

pub(crate) fn tell_answer(
	run: &ToolRun<'_>,
	template: &[String],
	file: &JudgedFile,
	ended: Captured,
) {
	let is_silent = is_blank(&ended.stdout);
	if !ended.passed() {
		let words = Captured {
			stdout: Vec::new(),
			..ended
		};
		run.fail(template, &file.path, &words);
	} else if is_silent && run.request().format.answer.blank_is_ignored {
		run.pass(&file.path);
	} else if is_silent && !is_blank(&file.content) {
		run.break_with(format!(
			"{program} printed nothing for {path}",
			path = file.path.display(),
			program = program(template),
		));
	} else if is_name(&ended.stdout, file) {
		run.break_with(format!(
			"{program} printed the name of {path}, not its content: take the option that lists files out of 'argument'",
			path = file.path.display(),
			program = program(template),
		));
	} else {
		run.compare(file, ended.stdout);
	}
}

fn is_name(printed: &[u8], file: &JudgedFile) -> bool {
	let name = file.path.as_os_str().as_bytes();
	printed.trim_ascii() == name && file.content.trim_ascii() != name
}
