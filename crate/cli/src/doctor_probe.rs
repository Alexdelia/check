use std::fs::create_dir_all;
use std::future::ready;
use std::path::Path;

use app::Environment;
use cli_core::doctor::{Executable, Probe, Status, is_on_path};
use cli_core::proc::{LocalFuture, Session};
use clock::{Clock as _, SystemClock};
use engine::idle_source_list;
use hook::HookState;
use tempfile::tempfile_in;
use trace::probe;
use tree::{GitVersion, OLDEST_GIT};
use ui::resource::{diagnostic, env_name, hinted_command, value};
use ui::{Label, Prose, label, prose};
use workspace::{OpenErrorKind, ProjectPlace};

use crate::cache_place::{CACHE_VARIABLE, nowhere};
use crate::doctor_listing::listing_status;
use crate::environment_status::environment_status_list;
use crate::failure::Failure;
use crate::hook_command::{hook_directory, state_name};
use crate::hook_config::{install_command, other_file, unread_setting};
use crate::prek_leftover::prek_leftover_list;
use crate::process_host::ProcessHost;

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
	let mut list: Vec<Box<dyn Probe>> = vec![answer(label!("git"), git_status(host))];
	if host.shell_setting().uses_nix() {
		list.push(needed(
			label!("nix"),
			prose!("[shell] nix = true builds the dev shell with nix"),
		));
	}
	list.push(optional(
		label!("notify-send"),
		prose!("install libnotify: a run over 1 minute ends with a notification"),
	));
	list.push(answer(label!("trace"), trace_status()));
	list.push(answer(label!("cache"), cache_status(host)));
	list.push(answer(label!("config"), config_status(host)));
	list.push(answer(label!("hook"), hook_status(host)));
	list.extend(listing_status(host).map(|status| answer(label!("listing"), status)));
	list.extend(
		environment_status_list(host)
			.into_iter()
			.map(|(name, status)| answer(name, status)),
	);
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
			help: prose!("set {} to a folder you can write", env_name(CACHE_VARIABLE)),
			prose: failure.notice().prose,
		},
	}
}

fn config_status(host: &ProcessHost) -> Status {
	let request = host.worktree_request(None);
	let cache = host.cache_or_nowhere().unwrap_or_else(|_| nowhere());
	let read = host.opened_setting(cache, &request);
	match read {
		Ok(_) => Status::Ok,
		Err(error) if error.kind == OpenErrorKind::Missing => {
			Status::Skipped(prose!("{}", diagnostic(None, None, &error.message)))
		}
		Err(error) => {
			let notice = Failure::from(error).notice();
			Status::Warned {
				help: notice
					.help
					.unwrap_or_else(|| prose!("{}", hinted_command(&["check", "list"]))),
				prose: notice.prose,
			}
		}
	}
}

fn git_status(host: &ProcessHost) -> Status {
	let missing = |prose| Status::Missing {
		help: prose!("install git {} or newer", value(&OLDEST_GIT.to_string())),
		prose,
	};
	match GitVersion::installed(host.capture, &host.caller.directory) {
		None => missing(prose!("not on PATH")),
		Some(version) if version < OLDEST_GIT => {
			missing(prose!("{} is too old", value(&version.to_string())))
		}
		Some(_) => Status::Ok,
	}
}

fn hook_status(host: &ProcessHost) -> Status {
	let directory = &host.caller.directory;
	let asked = || -> Result<Status, Failure> {
		let found = hook_directory(host)?;
		if let Some(refusal) = found.outside_setting() {
			return Ok(warned(&Failure::from(refusal.clone())));
		}
		if let Some(name) = prek_leftover_list(host.capture, directory)?.first() {
			return Ok(Status::Warned {
				help: prose!("{}", hinted_command(&["prek", "uninstall"])),
				prose: prose!("prek still runs from the git config: {}", value(name)),
			});
		}
		let known = found.setting();
		let wrong = found
			.status(
				&host.installed_program(found.program())?,
				known.clone().given().as_deref(),
			)?
			.into_iter()
			.find(|status| status.state != HookState::Current);
		if let Some(status) = wrong {
			return Ok(Status::Warned {
				help: install_command(&known),
				prose: prose!(
					"{} hook: {}",
					value(status.event.name()),
					value(state_name(status.state))
				),
			});
		}
		Ok(match other_file(host, known.clone()) {
			None => unread_setting(host, &known).map_or(Status::Ok, |unread| warned(&unread)),
			Some(difference) => Status::Warned {
				help: difference.help,
				prose: difference.prose,
			},
		})
	};
	if !in_repository(directory) {
		return Status::Skipped(prose!("no git repository here"));
	}
	asked().unwrap_or_else(|failure| warned(&failure))
}

fn idle_status(host: &ProcessHost) -> Option<Status> {
	let request = host.worktree_request(None);
	let root = ProjectPlace::find(host.capture, &host.caller.directory, &request.setting)
		.ok()?
		.root;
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

fn trace_status() -> Status {
	match probe() {
		Ok(()) => Status::Ok,
		Err(reason) => Status::Warned {
			help: prose!(
				"without it an own command runs every time, and check audit does not work"
			),
			prose: prose!("{}", diagnostic(None, None, &reason.to_string())),
		},
	}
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
