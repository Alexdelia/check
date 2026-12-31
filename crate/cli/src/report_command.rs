use std::ffi::OsString;
use std::fs;
use std::io::ErrorKind;

use app::{Context, Exit};
use cli_core::replay::{RunChoice, RunSelector, View, resolved_run, show_run_with};
use ui::run_dir::LATEST;
use ui::{OutputOption, label, mode};

use crate::failure::Failure;
use crate::json_refusal::asks_json;
use crate::screen::Screen;

const DOCUMENT_NAME: &str = "report.json";

pub(crate) fn report_command(
	selector: &RunSelector,
	argument_list: &[OsString],
	option: OutputOption,
	mut context: Context<'_>,
) -> Exit {
	let chosen = newest_by_default(selector);
	if asks_json(argument_list) {
		return document(&chosen, option, &mut context);
	}
	let setting = engine::report_setting(&context, selector.report.verbose);
	let shown = show_run_with(View::Report, &chosen, setting, option, context.reborrowed());
	if chosen.run.is_none() || shown != Exit::Ok {
		return shown;
	}
	match document_text(&chosen, option, &mut context) {
		Ok(_) => shown,
		Err(failure) => Screen::new(&mut context, option, false).failed(&failure),
	}
}

fn document(selector: &RunSelector, option: OutputOption, context: &mut Context<'_>) -> Exit {
	let result = document_text(selector, option, context);
	let mut screen = Screen::new(context, option, true);
	let shown = result.and_then(|text| screen.text(&text).map(|()| Exit::Ok));
	screen.reported(shown)
}

fn document_text(
	selector: &RunSelector,
	option: OutputOption,
	context: &mut Context<'_>,
) -> Result<String, Failure> {
	let choice = selector
		.run
		.as_ref()
		.ok_or_else(|| Failure::usage("no run is chosen"))?;
	let error_mode = mode(
		&option,
		context.stdio.terminal(),
		&context.env.ui,
		context.theme,
	);
	let run = resolved_run(
		context.stdio,
		error_mode,
		context.env,
		context.run_setting,
		choice,
		selector.any_scope,
	)
	.map_err(|exit| Failure::new(exit, "no such run, stderr has the cause"))?;
	fs::read_to_string(run.dir.join(DOCUMENT_NAME)).map_err(|error| {
		let name = run.dir.file_name().unwrap_or_default().to_string_lossy();
		let cause = if error.kind() == ErrorKind::NotFound {
			"it was stopped or still runs".to_owned()
		} else {
			error.to_string()
		};
		Failure::new(
			Exit::Unavailable,
			format!("the run {name} has no {DOCUMENT_NAME}: {cause}"),
		)
	})
}

pub(crate) fn newest_by_default(selector: &RunSelector) -> RunSelector {
	let newest = || Some(RunChoice::Process(label!("check")));
	RunSelector {
		run: match &selector.run {
			None if selector.list => None,
			None => newest(),
			Some(RunChoice::Run(name)) if name == LATEST => newest(),
			chosen => chosen.clone(),
		},
		..selector.clone()
	}
}
