use std::ffi::OsString;

use app::{Context, Exit};
use clock::{Clock as _, SystemClock};
use engine::{EngineHost, HookRequest};
use hook::HookEvent;
use launcher::FileLimit;
use notification::{Notification, notification_due, notify};
use ui::OutputOption;

use crate::audit::audit_command;
use crate::cache_command::{CachePlace, cache_clean, cache_status};
use crate::command::{AuditArgument, CacheCommand, Cli, Command, HookCommand};
use crate::core_command::core_command;
use crate::failure::Failure;
use crate::hook_command::{hook_install, hook_status, hook_uninstall};
use crate::init::init_command;
use crate::list_command::list_command;
use crate::machine::{verify_git, verify_run};
use crate::process_host::ProcessHost;
use crate::run_argument::ConfigArgument;
use crate::run_command::run_command;
use crate::schema_command::schema_command;
use crate::screen::Screen;
use crate::snapshot_place::known_root_list;
use crate::standard_input::piped_input;

pub(crate) fn dispatch(
	cli: &Cli,
	clock: SystemClock,
	argument_list: &[OsString],
	option: OutputOption,
	mut context: Context<'_>,
) -> Exit {
	let json = cli.wants_json();
	let host = match ProcessHost::of(&context) {
		Ok(host) => host,
		Err(failure) => return Screen::new(&mut context, option, json).failed(&failure),
	};
	let Some(command) = &cli.command else {
		if let Err(failure) = verify_run(&host) {
			return Screen::new(&mut context, option, json).failed(&failure);
		}
		return run_command(&cli.run, &host, clock, argument_list, option, context);
	};
	let mut printed = |shown: &dyn Fn(&mut Screen<'_>) -> Result<Exit, Failure>| {
		let mut screen = Screen::new(&mut context, option, json);
		let result = shown(&mut screen);
		screen.reported(result)
	};
	match command {
		Command::Audit(argument) => audited(argument, &host, clock, option, context),
		Command::Cache { command: chosen } => {
			printed(&|screen| cache(chosen.as_ref(), &host, clock, screen))
		}
		Command::Core(core) => core_command(core, &host, argument_list, option, context),
		Command::Hook(HookCommand::Install(argument)) => printed(&|screen| {
			verify_git(&host)?;
			hook_install(argument, &host, screen)
		}),
		Command::Hook(HookCommand::Run {
			event,
			argument_list: given,
			config,
		}) => {
			let request = hook_request(*event, given, config, &host);
			hook_run(request, &host, clock, argument_list, option, context)
		}
		Command::Hook(HookCommand::Status) => printed(&|screen| {
			verify_git(&host)?;
			hook_status(&host, screen)
		}),
		Command::Hook(HookCommand::Uninstall) => printed(&|screen| {
			verify_git(&host)?;
			hook_uninstall(&host, screen)
		}),
		Command::Init(argument) => printed(&|screen| init_command(argument, &host, screen)),
		Command::List(argument) => printed(&|screen| list_command(argument, &host, screen)),
		Command::Schema => printed(&schema_command),
	}
}

fn audited(
	argument: &AuditArgument,
	host: &ProcessHost,
	clock: SystemClock,
	option: OutputOption,
	mut context: Context<'_>,
) -> Exit {
	let runtime = context.runtime;
	let mut screen = Screen::new(&mut context, option, false);
	let result =
		verify_run(host).and_then(|()| audit_command(argument, host, clock, runtime, &mut screen));
	let exit = screen.reported(result);
	if notification_due(clock.elapsed(), exit, context.env.ui.claude_code) {
		let notification = Notification {
			command: "check audit",
			target: Some(&argument.name),
		};
		notify(&mut context, option, &notification, exit, None, clock.now());
	}
	exit
}

fn cache(
	chosen: Option<&CacheCommand>,
	host: &ProcessHost,
	clock: SystemClock,
	screen: &mut Screen<'_>,
) -> Result<Exit, Failure> {
	let folder = host.cache()?;
	let place = CachePlace {
		snapshot_root_list: known_root_list(&folder, &host.snapshot_root_list),
		cache: folder,
	};
	match chosen {
		Some(CacheCommand::Clean { older_than }) => {
			cache_clean(&place, clock.now(), *older_than, screen)
		}
		Some(CacheCommand::Status) | None => cache_status(&place, clock.now(), screen),
	}
}

fn hook_request(
	event: HookEvent,
	given: &[OsString],
	config: &ConfigArgument,
	host: &ProcessHost,
) -> HookRequest {
	HookRequest {
		argument_list: given.to_vec(),
		event,
		setting: host.setting_request(config.path.as_deref()),
		stdin: Vec::new(),
	}
}

fn hook_run(
	mut request: HookRequest,
	host: &ProcessHost,
	clock: SystemClock,
	argument_list: &[OsString],
	option: OutputOption,
	mut context: Context<'_>,
) -> Exit {
	let prepared = verify_run(host).and_then(|()| {
		let cache = host.cache_for_commit()?;
		if request.event == HookEvent::PrePush {
			request.stdin = piped_input().map_err(|error| {
				Failure::new(Exit::IoError, format!("cannot read stdin: {error}"))
			})?;
		}
		Ok(cache)
	});
	let cache = match prepared {
		Ok(cache) => cache,
		Err(failure) => return Screen::new(&mut context, option, false).failed(&failure),
	};
	let engine_host = EngineHost {
		cache: &cache,
		caller: &host.caller,
		capture: host.capture,
		file_limit: Some(FileLimit::raised()),
		has_terminal: host.has_terminal,
		running: host.running.as_ref(),
		started: clock.elapsed(),
	};
	engine::run_hook(&engine_host, &request, argument_list, option, context)
}
