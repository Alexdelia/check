use std::ffi::OsString;

use app::{Context, Exit};
use cli_core::config::{ConfigCommand, ConfigEnv, SchemaView, file_path};
use cli_core::doctor::Probe;
use cli_core::{Command, Mount};
use ui::OutputOption;

use crate::doctor_probe::probe_list;
use crate::process_host::ProcessHost;
use crate::report_command::report_command;
use crate::screen::Screen;
use crate::user_setting::UserSetting;

pub(crate) fn core_command(
	command: &Command,
	host: &ProcessHost,
	argument_list: &[OsString],
	option: OutputOption,
	mut context: Context<'_>,
) -> Exit {
	if let Command::Report(selector) = command {
		return report_command(selector, argument_list, option, context);
	}
	let owned_list = if matches!(command, Command::Doctor) {
		probe_list(host)
	} else {
		Vec::new()
	};
	let borrowed_list: Vec<&dyn Probe> = owned_list.iter().map(AsRef::as_ref).collect();
	let mount = Mount {
		config: &SchemaView::<UserSetting>::new(()),
		probe_list: &borrowed_list,
		shell_extra: &[],
	};
	let exit = cli_core::dispatch(command, argument_list, option, &mount, context.reborrowed());
	if exit == Exit::Ok && matches!(command, Command::Config(ConfigCommand::Init)) {
		let written = file_path(context.env.app, &ConfigEnv::from(context.env));
		let mut screen = Screen::new(&mut context, option, false);
		let shown = written.map_or(Ok(()), |path| {
			screen.text(&format!("{path}\n", path = path.display()))
		});
		return screen.reported(shown.map(|()| exit));
	}
	exit
}
