use std::fs::create_dir_all;
use std::future::ready;
use std::path::Path;

use app::Environment;
use cli_core::doctor::{Executable, Probe, Status, is_on_path};
use cli_core::proc::{LocalFuture, Session};
use clock::{Clock as _, SystemClock};
use engine::idle_source_list;
use hook::{HookDirectory, HookState};
use tempfile::tempfile_in;
use ui::resource::{diagnostic, env_name, hinted_command, value};
use ui::{Label, Prose, label, prose};

use crate::failure::Failure;
use crate::hook_command::state_name;
use crate::prek_leftover::prek_leftover_list;
use crate::process_host::ProcessHost;
use crate::project_root::{ProjectRoot, SettingSource};

#[derive(Clone, Debug)]
struct Answer {
	name: Label,
	status: Status,
}

#[derive(Clone, Debug)]
struct Optional {
	loss: Prose,
	name: Label,
}

impl Probe for Answer {
	fn label(&self) -> Label {
		self.name.clone()
	}

	fn status<'session>(
		&'session self,
		_: &'session Session<'_>,
		_: &'session Environment,
	) -> LocalFuture<'session, Status> {
		Box::pin(ready(self.status.clone()))
	}
}

impl Probe for Optional {
	fn label(&self) -> Label {
		self.name.clone()
	}

	fn status<'session>(
		&'session self,
		_: &'session Session<'_>,
		env: &'session Environment,
	) -> LocalFuture<'session, Status> {
		Box::pin(ready(if is_on_path(&env.path, self.name.as_str()) {
			Status::Ok
		} else {
			Status::Warned {
				help: self.loss.clone(),
				prose: prose!("not on PATH"),
			}
		}))
	}
}

pub(crate) fn probe_list(host: &ProcessHost) -> Vec<Box<dyn Probe>> {
	let mut list: Vec<Box<dyn Probe>> = vec![
		needed(label!("git"), prose!("nothing is compared without git")),
		needed(label!("bash"), prose!("the dev shell is read with bash")),
		needed(
			label!("setsid"),
			prose!("install util-linux: a check is stopped with its children through setsid"),
		),
	];
	if uses_nix(host) {
		list.push(needed(
			label!("nix"),
			prose!("[shell] nix = true builds the dev shell with nix"),
		));
	}
	list.push(optional(
		label!("notify-send"),
		prose!("install libnotify: a run over 1 minute ends with a notification"),
	));
	list.push(optional(
		label!("strace"),
		prose!("check audit and input = \"recorded\" need strace"),
	));
	list.push(answer(label!("cache"), cache_status(host)));
	list.push(answer(label!("hook"), hook_status(host)));
	list.extend(idle_status(host).map(|status| answer(label!("source"), status)));
	list
}

fn answer(name: Label, status: Status) -> Box<dyn Probe> {
	Box::new(Answer { name, status })
}

fn cache_status(host: &ProcessHost) -> Status {
	let written = host.cache().and_then(|cache| {
		create_dir_all(cache.root())
			.and_then(|()| tempfile_in(cache.root()))
			.map_err(|error| Failure::at(cache.root(), &error))
	});
	match written {
		Ok(_file) => Status::Ok,
		Err(failure) => Status::Missing {
			help: prose!(
				"set {} to a folder you can write",
				env_name("CHECK_CACHE_DIR")
			),
			prose: failure.notice().prose,
		},
	}
}

fn hook_status(host: &ProcessHost) -> Status {
	let directory = &host.caller.directory;
	let asked = || -> Result<Status, Failure> {
		let found = HookDirectory::find(host.capture, directory)?;
		if let Some(refusal) = found.outside_setting() {
			return Ok(warned(&Failure::from(refusal.clone())));
		}
		if let Some(name) = prek_leftover_list(host.capture, directory)?.first() {
			return Ok(Status::Warned {
				help: prose!("{}", hinted_command(&["prek", "uninstall"])),
				prose: prose!("prek still runs from the git config: {}", value(name)),
			});
		}
		let wrong = found
			.status(&host.installed_program()?)?
			.into_iter()
			.find(|status| status.state != HookState::Current);
		Ok(wrong.map_or(Status::Ok, |status| Status::Warned {
			help: prose!("{}", hinted_command(&["check", "hook", "install"])),
			prose: prose!(
				"{} hook: {}",
				value(status.event.name()),
				value(state_name(status.state))
			),
		}))
	};
	if !in_repository(directory) {
		return Status::Skipped(prose!("no git repository here"));
	}
	asked().unwrap_or_else(|failure| warned(&failure))
}

fn idle_status(host: &ProcessHost) -> Option<Status> {
	let root = ProjectRoot::find(host).ok()?.path;
	let now = SystemClock::start().now();
	let path_list = idle_source_list(&host.cache().ok()?, &root, now).ok()??;
	if path_list.is_empty() {
		return Some(Status::Ok);
	}
	let names = path_list
		.iter()
		.map(|path| path.display().to_string())
		.collect::<Vec<_>>()
		.join(", ");
	Some(Status::Warned {
		help: prose!("declare it with mod, or build it in a check (its feature, --all-targets)"),
		prose: prose!("compiled by nothing: {}", value(&names)),
	})
}

fn in_repository(directory: &Path) -> bool {
	directory
		.ancestors()
		.any(|folder| folder.join(".git").exists())
}

fn needed(name: Label, help: Prose) -> Box<dyn Probe> {
	Box::new(Executable { help, name })
}

fn optional(name: Label, loss: Prose) -> Box<dyn Probe> {
	Box::new(Optional { loss, name })
}

fn uses_nix(host: &ProcessHost) -> bool {
	ProjectRoot::find(host)
		.and_then(|root| root.setting(&SettingSource::Worktree))
		.is_ok_and(|project| project.shell.nix)
}

fn warned(failure: &Failure) -> Status {
	Status::Warned {
		help: failure
			.help
			.clone()
			.unwrap_or_else(|| prose!("{}", hinted_command(&["check", "hook", "status"]))),
		prose: prose!("{}", diagnostic(None, None, &failure.message)),
	}
}
