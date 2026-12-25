use app::{Context, Exit};
use cli_core::replay::{RunChoice, RunSelector, View, show_run_with};
use ui::run_dir::LATEST;
use ui::{OutputOption, label};

pub(crate) fn report_command(
	selector: &RunSelector,
	option: OutputOption,
	context: Context<'_>,
) -> Exit {
	let setting = engine::report_setting(&context, selector.report.verbose);
	show_run_with(
		View::Report,
		&newest_by_default(selector),
		setting,
		option,
		context,
	)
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
