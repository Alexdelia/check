use setting::ToolCommand;

const SILENT_CODE: i32 = 0;

pub(crate) fn passed(command: &ToolCommand, exit: Option<i32>) -> Option<bool> {
	let code = exit?;
	if command.pass_exit_list.contains(&code) {
		return Some(true);
	}
	(command.finding_exit_list.is_empty() || command.finding_exit_list.contains(&code))
		.then_some(false)
}

pub(crate) fn remark(exit: Option<i32>) -> Option<String> {
	match exit {
		None => Some("killed by a signal".to_owned()),
		Some(SILENT_CODE) => None,
		Some(code) => Some(format!("exit code {code}")),
	}
}
