use std::ffi::OsString;

use app::{AppId, Environment, Exit};
use launcher::launch;
use ui::resource::io_error;
use ui::{Notice, OutputOption, Stdio, Theme, mode, prose, report_error};

pub(crate) fn launched(
	app: AppId,
	theme: &'static Theme,
	argument_list: &[OsString],
) -> Option<Exit> {
	let ended = launch(argument_list)?;
	if !ended.is_told {
		let env = Environment::from_process(app);
		let mut stdio = Stdio::process(&env.ui);
		let mode = mode(&OutputOption::default(), stdio.terminal(), &env.ui, theme);
		let notice = Notice::from(prose!(
			"cannot start the command: {}",
			io_error(&ended.error)
		));
		drop(report_error(&mut stdio, mode, &notice));
	}
	Some(Exit::OsError)
}
