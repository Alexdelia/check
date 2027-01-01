use std::path::PathBuf;

use app::Exit;
use hook::{HookAction, HookChange, HookDirectory, HookState, HookStatus};
use ui::prose;
use ui::resource::{diagnostic, hinted_command, path, value};
use workspace::{ProjectPlace, TerminalFile, repository_error};

use crate::command::InstallArgument;
use crate::failure::Failure;
use crate::hook_config::{HookedFile, install_command, other_file, unread_setting};
use crate::prek_leftover::prek_leftover_list;
use crate::process_host::ProcessHost;
use crate::screen::Screen;
use crate::shell_project::is_of_this_project;
use crate::table::Cell;

pub(crate) fn hook_directory(host: &ProcessHost) -> Result<HookDirectory, Failure> {
	let directory = &host.caller.directory;
	if let Some(error) = repository_error(host.capture, directory) {
		return Err(error.into());
	}
	Ok(HookDirectory::find(host.capture, directory)?)
}

pub(crate) fn hook_install(
	argument: &InstallArgument,
	host: &ProcessHost,
	screen: &mut Screen<'_>,
) -> Result<Exit, Failure> {
	if argument
		.shell_file
		.as_deref()
		.is_some_and(|file| !is_of_this_project(file, host))
	{
		screen.info(&[diagnostic(
			None,
			None,
			"the dev shell is the one of another project, no git hook was written",
		)])?;
		return Ok(Exit::Ok);
	}
	let start = &host.caller.directory;
	if let Some(error) = repository_error(host.capture, start) {
		return Err(error.into());
	}
	if let Some(taken_out) = HookDirectory::take_out_own_folder(host.capture, start)? {
		screen.info(&[
			diagnostic(
				None,
				None,
				"removed core.hooksPath, it named the hook folder of git:",
			),
			path::file(&taken_out),
		])?;
	}
	let directory = hook_directory(host)?;
	if let Some(refusal) = directory.outside_setting() {
		return Err(Failure::from(refusal.clone()));
	}
	let chosen = HookedFile::chosen(argument.config.path.as_deref(), host, directory.setting())?;
	let change_list = directory.install(
		&host.installed_program(directory.program())?,
		chosen.path.as_deref(),
	)?;
	let _: Option<()> = keep_terminal(host).ok();
	shown_change(&change_list, screen)?;
	if let Some(failure) = chosen.warning {
		let notice = failure.notice();
		screen.warning(notice.prose, notice.help)?;
	}
	warned_leftover(host, screen)?;
	Ok(Exit::Ok)
}

fn keep_terminal(host: &ProcessHost) -> Result<(), Failure> {
	let place = ProjectPlace::around(
		host.capture,
		&host.caller.directory,
		&host.setting_request(None),
	)?;
	let folder = host.cache_or_nowhere()?.repository(place.common_dir());
	if host.has_terminal || !folder.terminal().exists() {
		let _: Option<()> = TerminalFile::of(&host.caller)
			.write(&folder, &place.root)
			.ok();
	}
	Ok(())
}

pub(crate) fn hook_status(host: &ProcessHost, screen: &mut Screen<'_>) -> Result<Exit, Failure> {
	let directory = hook_directory(host)?;
	let known = directory.setting();
	let given = known.clone().given();
	let status_list = directory.status(
		&host.installed_program(directory.program())?,
		given.as_deref(),
	)?;
	shown_status(&status_list, screen)?;
	if let Some(read) = &given {
		screen.info(&[
			diagnostic(None, None, "the git hooks read"),
			path::file(read),
		])?;
	}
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
			Some(install_command(&known)),
		)?;
	}
	if let Some(unread) = unread_setting(host, &known) {
		let notice = unread.notice();
		screen.warning(notice.prose, notice.help)?;
	}
	if let Some(difference) = other_file(host, known) {
		screen.warning(difference.prose, Some(difference.help))?;
	}
	warned_leftover(host, screen)?;
	Ok(Exit::Ok)
}

pub(crate) fn hook_uninstall(host: &ProcessHost, screen: &mut Screen<'_>) -> Result<Exit, Failure> {
	let start = &host.caller.directory;
	if let Some(error) = repository_error(host.capture, start) {
		return Err(error.into());
	}
	let own = HookDirectory::find_own(host.capture, start)?;
	let used = HookDirectory::find(host.capture, start)
		.ok()
		.filter(|used| used.path() != own.path());
	for directory in used.iter().chain([&own]) {
		shown_change(&directory.uninstall()?, screen)?;
	}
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

fn shown_status(status_list: &[HookStatus], screen: &mut Screen<'_>) -> Result<(), Failure> {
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
	screen.table(&row_list)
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
