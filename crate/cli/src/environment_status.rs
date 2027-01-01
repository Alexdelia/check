use std::path::Path;

use capture::{Call, Capture};
use cli_core::doctor::Status;
use environment::{Caller, EnvironmentKind, EnvironmentSearch, unusable_home};
use ui::resource::{diagnostic, path};
use ui::{Label, label, prose};
use workspace::{ProjectPlace, TerminalFile};

use crate::process_host::ProcessHost;

pub(crate) fn environment_status_list(host: &ProcessHost) -> Vec<(Label, Status)> {
	let mut status_list = found_list(host);
	if let Some(home) = unusable_home(&host.caller) {
		let status = Status::Skipped(prose!("private, {} cannot be written", path::file(&home)));
		status_list.push((label!("home"), status));
	}
	status_list
}

fn found_list(host: &ProcessHost) -> Vec<(Label, Status)> {
	let Ok(place) = host.place(&host.setting_request(None)) else {
		return Vec::new();
	};
	let has_shell = host
		.found_setting(&host.worktree_request(None))
		.is_ok_and(|found| found.project.shell.nix);
	let caller = known_caller(host, &place);
	let survey = EnvironmentSearch {
		caller: &caller,
		directory: &host.caller.directory,
		has_shell,
		is_tracked: &|name| is_tracked(host.capture, &place.root, name),
		joins_the_active: false,
		root: &place.root,
	}
	.survey();
	let mut status_list: Vec<(Label, Status)> = survey
		.found_list
		.iter()
		.filter(|found| survey.left_out.is_none() || found.kind != EnvironmentKind::Python)
		.map(|found| (name(found.kind), Status::Ok))
		.collect();
	if let Some(text) = survey.rival_text(&place.root) {
		let status = Status::Warned {
			help: prose!("activate one, or name it .venv"),
			prose: prose!("{}", diagnostic(None, None, &text)),
		};
		status_list.push((name(EnvironmentKind::Python), status));
	}
	if let Some(text) = survey.left_out_text(&place.root) {
		let status = Status::Warned {
			help: prose!("name the one to use .venv"),
			prose: prose!("{}", diagnostic(None, None, &text)),
		};
		status_list.push((name(EnvironmentKind::Python), status));
	}
	status_list
}

fn is_tracked(capture: &dyn Capture, root: &Path, name: &Path) -> bool {
	let call = Call::new("git", root)
		.argument_list(["--literal-pathspecs", "ls-files", "--error-unmatch", "--"])
		.argument(name);
	capture
		.run(&call)
		.is_ok_and(|captured| captured.code == Some(0_i32))
}

fn known_caller(host: &ProcessHost, place: &ProjectPlace) -> Caller {
	let cache = if host.has_terminal {
		None
	} else {
		host.cache_or_nowhere().ok()
	};
	cache.map_or_else(
		|| host.caller.clone(),
		|known| {
			let folder = known.repository(place.common_dir());
			TerminalFile::completed(&host.caller, &folder, &place.root)
		},
	)
}

const fn name(kind: EnvironmentKind) -> Label {
	match kind {
		EnvironmentKind::Conda => label!("conda"),
		EnvironmentKind::Flutter => label!("flutter"),
		EnvironmentKind::Python => label!("python"),
	}
}
