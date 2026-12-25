use std::env::var_os;
use std::ffi::OsString;

use app::{AppId, Environment, Exit};
use capture::replaced_by;
use engine::TARGET_RUNNER;
use rust::target_runner_call;
use ui::resource::io_error;
use ui::{Notice, OutputOption, Stdio, Theme, mode, prose, report_error};

const RUNNER_START: usize = 2;

pub(crate) fn target_runner(
	app: AppId,
	theme: &'static Theme,
	argument_list: &[OsString],
) -> Option<Exit> {
	let is_runner = argument_list
		.get(1)
		.is_some_and(|name| name == TARGET_RUNNER);
	let given = argument_list.get(RUNNER_START..).filter(|_| is_runner)?;
	let call = target_runner_call(given, &|name| var_os(name))?;
	let error = replaced_by(&call);
	let env = Environment::from_process(app);
	let mut stdio = Stdio::process(&env.ui);
	let mode = mode(&OutputOption::default(), stdio.terminal(), &env.ui, theme);
	let notice = Notice::from(prose!("cannot start the test: {}", io_error(&error)));
	drop(report_error(&mut stdio, mode, &notice));
	Some(Exit::OsError)
}
