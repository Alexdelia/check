use std::path::PathBuf;

use app::Exit;
use hook::{HookAction, HookChange, HookDirectory, HookState};
use ui::prose;
use ui::resource::{diagnostic, hinted_command, path, value};
use workspace::repository_error;

use crate::failure::Failure;
use crate::prek_leftover::prek_leftover_list;
use crate::process_host::ProcessHost;
use crate::screen::Screen;
use crate::table::Cell;

pub(crate) fn hook_directory(host: &ProcessHost) -> Result<HookDirectory, Failure> {
	let directory = &host.caller.directory;
	if let Some(error) = repository_error(host.capture, directory) {
		return Err(error.into());
	}
	Ok(HookDirectory::find(host.capture, directory)?)
}

pub(crate) fn hook_install(host: &ProcessHost, screen: &mut Screen<'_>) -> Result<Exit, Failure> {
	let directory = hook_directory(host)?;
	if let Some(refusal) = directory.outside_setting() {
		return Err(Failure::from(refusal.clone()));
	}
	let change_list = directory.install(&host.installed_program()?)?;
	shown_change(&change_list, screen)?;
	warned_leftover(host, screen)?;
	Ok(Exit::Ok)
}

pub(crate) fn hook_status(host: &ProcessHost, screen: &mut Screen<'_>) -> Result<Exit, Failure> {
	let directory = hook_directory(host)?;
	let status_list = directory.status(&host.installed_program()?)?;
	let row_list: Vec<Vec<Cell>> = status_list
		.iter()
		.map(|status| {
			vec![
				Cell::new(value(status.event.name())),
				Cell::new(value(state_name(status.state))),
				Cell::new(path::file(&status.path)),
			]
		})
		.collect();
	screen.table(&row_list)?;
	for warning in status_list
		.iter()
		.filter_map(|status| status.warning.as_deref())
	{
		screen.warning(prose!("{}", diagnostic(None, None, warning)), None)?;
	}
	let refusal = directory.outside_setting();
	if let Some(cause) = refusal {
		let notice = Failure::from(cause.clone()).notice();
		screen.warning(notice.prose, notice.help)?;
	}
	let is_partial = status_list
		.iter()
		.any(|status| status.state != HookState::Current);
	if refusal.is_none() && is_partial {
		screen.warning(
			prose!("not every git hook runs this check"),
			Some(prose!("{}", hinted_command(&["check", "hook", "install"]))),
		)?;
	}
	warned_leftover(host, screen)?;
	Ok(Exit::Ok)
}

pub(crate) fn hook_uninstall(host: &ProcessHost, screen: &mut Screen<'_>) -> Result<Exit, Failure> {
	let directory = hook_directory(host)?;
	shown_change(&directory.uninstall()?, screen)?;
	Ok(Exit::Ok)
}

pub(crate) const fn state_name(state: HookState) -> &'static str {
	match state {
		HookState::Current => "current",
		HookState::Foreign => "foreign",
		HookState::Missing => "missing",
		HookState::Outdated => "outdated",
	}
}

const fn action_name(action: HookAction) -> &'static str {
	match action {
		HookAction::Created => "created",
		HookAction::Kept => "kept",
		HookAction::KeptAside => "kept-aside",
		HookAction::Removed => "removed",
		HookAction::Replaced => "replaced",
		HookAction::Restored => "restored",
	}
}

fn shown_change(change_list: &[HookChange], screen: &mut Screen<'_>) -> Result<(), Failure> {
	let row_list: Vec<Vec<Cell>> = change_list
		.iter()
		.filter(|change| change.action != HookAction::Kept)
		.map(|change| {
			vec![
				Cell::new(value(change.event.name())),
				Cell::new(value(action_name(change.action))),
				Cell::new(path::file(&change.path)),
			]
		})
		.collect();
	screen.table(&row_list)?;
	for warning in change_list
		.iter()
		.filter_map(|change| change.warning.as_deref())
	{
		screen.warning(prose!("{}", diagnostic(None, None, warning)), None)?;
	}
	Ok(())
}

fn warned_leftover(host: &ProcessHost, screen: &mut Screen<'_>) -> Result<(), Failure> {
	let directory: &PathBuf = &host.caller.directory;
	let leftover_list = prek_leftover_list(host.capture, directory)?;
	if leftover_list.is_empty() {
		return Ok(());
	}
	screen.warning(
		prose!(
			"prek still runs from the git config: {}",
			value(&leftover_list.join(" "))
		),
		Some(prose!("{}", hinted_command(&["prek", "uninstall"]))),
	)
}
