use std::ffi::OsStr;
use std::fs::{OpenOptions, create_dir_all};
use std::io::{self, ErrorKind, Write as _};
use std::iter::once;
use std::path::{Path, PathBuf};

use app::Exit;
use setting::{initial_file, preset};
use shell::{ShellError, ShellRequest, build_env, has_nix};
use tree::plain_tree;
use ui::prose;
use ui::resource::{diagnostic, hinted_command, path};
use workspace::{FoundSetting, ProjectPlace, SettingFile};

use super::draft::{Draft, MissingCheck};
use super::hook_translation::{SOURCE_NAME, translate_file};
use super::init_notice::{named_next, told};
use super::repository_view::RepositoryView;
use super::source_hook::SourceFile;
use crate::command::InitArgument;
use crate::failure::{Failure, Place};
use crate::machine::verify_git;
use crate::process_host::ProcessHost;
use crate::screen::Screen;

const FLAKE_CHECK_LIST: [&str; 2] = ["checks =", "checks."];
const FLAKE_NAME: &str = "flake.nix";
const NOTICE: &str = "building the dev shell, its PATH decides which presets fit";
const SHELL_KEY: &str = "init";
const SHELL_VARIABLE: &str = "CHECK_SHELL";
const UNREAD_EXIT: Exit = Exit::Code(1);
const WITHOUT_NIX: &str = "nix is not on the PATH, the programs of this terminal are used; where nix is, write `nix = true` under `[shell]`";

pub(crate) fn init_command(
	argument: &InitArgument,
	host: &ProcessHost,
	screen: &mut Screen<'_>,
) -> Result<Exit, Failure> {
	verify_git(host)?;
	let (place, setting) = written_place(argument, host)?;
	let file = place.root.join(&setting.path);
	if !argument.print && file.symlink_metadata().is_ok() {
		return Err(already_there(&setting));
	}
	let mut view = RepositoryView {
		caller_path: host.caller.search_path(),
		path_list: listed(&place)?,
		root: place.root.clone(),
		search_path: host.caller.search_path(),
	};
	let is_without_nix = proposed(&view).uses_nix && !inherits(host) && !is_nix_here(host);
	if proposed(&view).uses_nix && !is_without_nix {
		view.search_path = shell_path(argument, host, &place, screen)?;
	}
	let (mut draft, unfit_list) = drafted(&view);
	if is_without_nix {
		draft.uses_nix = false;
		draft.note(FLAKE_NAME, WITHOUT_NIX);
	}
	let text = draft.text();
	drop(view.loaded(&text)?);
	if argument.print {
		screen.text(&text)?;
	} else {
		written(&file, &setting, &text)?;
		screen.info(&[diagnostic(None, None, "wrote"), path::file(&setting.path)])?;
	}
	told(&draft, &unfit_list, &setting, screen)?;
	if !argument.print && !draft.check_list.is_empty() {
		named_next(argument, &setting, screen)?;
	}
	Ok(if draft.is_unread {
		UNREAD_EXIT
	} else {
		Exit::Ok
	})
}

pub(crate) fn drafted(view: &RepositoryView) -> (Draft, Vec<MissingCheck>) {
	let mut draft = proposed(view);
	let unfit_list = unfit_list(view, &draft);
	for missing in &unfit_list {
		draft.remove(&missing.name);
	}
	if let Some(source) = source_file(view) {
		translate_file(&source, view, &mut draft);
		if !source.holds_nothing() {
			draft.suggest_untranslated();
		}
	}
	if view
		.text(Path::new(FLAKE_NAME))
		.is_some_and(|flake| holds_flake_check(&flake))
	{
		draft.note(
			FLAKE_NAME,
			"its `checks` are not translated, keep what only nix can judge with the preset nix-build and its key `attribute`",
		);
	}
	let is_open = |unfit: &MissingCheck| {
		draft
			.check_list
			.iter()
			.all(|check| check.name != unfit.name)
	};
	let open_list = unfit_list.into_iter().filter(is_open).collect();
	(draft, open_list)
}

fn already_there(setting: &SettingFile) -> Failure {
	Failure::usage(format!(
		"{name} is already here, init never changes it",
		name = setting.path.display()
	))
	.with_command(&["check", "init", "--print"])
}

fn explained(error: &ShellError) -> String {
	let detail_list = error.detail_list();
	once(error.message.as_str())
		.chain(detail_list.iter().map(|line| line.trim()))
		.collect::<Vec<_>>()
		.join(" ")
}

fn holds_flake_check(flake: &str) -> bool {
	flake
		.lines()
		.map(str::trim_start)
		.any(|line| FLAKE_CHECK_LIST.iter().any(|start| line.starts_with(start)))
}

fn inherits(host: &ProcessHost) -> bool {
	let chosen = host.caller.variable(SHELL_VARIABLE).and_then(OsStr::to_str);
	matches!(chosen, Some("inherit" | "off"))
}

fn is_nix_here(host: &ProcessHost) -> bool {
	has_nix(&|name| host.caller.variable(name).map(OsStr::to_owned))
}

fn listed(place: &ProjectPlace) -> Result<Vec<PathBuf>, Failure> {
	let tree = match &place.git {
		Some(git) => git.worktree_tree()?.tree,
		None => plain_tree(&place.root).map_err(|error| Failure::at(&place.root, &error))?,
	};
	Ok(tree.iter().map(|(path, _)| path.to_path_buf()).collect())
}

fn proposed(view: &RepositoryView) -> Draft {
	Draft::read(&initial_file(&view.path_reference_list(), &|path| {
		view.text(path)
	}))
}

fn shell_path(
	argument: &InitArgument,
	host: &ProcessHost,
	place: &ProjectPlace,
	screen: &mut Screen<'_>,
) -> Result<Vec<PathBuf>, Failure> {
	let caller = &host.caller;
	if inherits(host) {
		return Ok(caller.search_path());
	}
	if !argument.print {
		screen.info(&[diagnostic(None, None, NOTICE)])?;
	}
	let repository = host.cache()?.repository(place.common_dir());
	let request = ShellRequest {
		attribute: None,
		built_after: None,
		directory: &repository.shell(),
		key: SHELL_KEY,
		root: &place.root,
		temporary: &repository.temporary(),
	};
	build_env(
		host.capture,
		&request,
		&|name| caller.variable(name).map(OsStr::to_owned),
		&|_| Some(SHELL_KEY.to_owned()),
	)
	.map(|env| env.path_list)
	.map_err(|error| Failure {
		place: error.place.clone().map(|found| Place {
			column: found.column,
			line: Some(found.line),
			path: found.path,
		}),
		..Failure::new(
			Exit::Code(1),
			format!(
				"the dev shell does not build: {message}",
				message = explained(&error)
			),
		)
		.with_help(prose!(
			"fix it, or look at the PATH of this terminal: {}",
			hinted_command(&["env", "CHECK_SHELL=inherit", "check", "init"])
		))
	})
}

fn source_file(view: &RepositoryView) -> Option<SourceFile> {
	let path = Path::new(SOURCE_NAME);
	view.holds(path).then(|| {
		view.text(path)
			.map_or_else(SourceFile::unreadable, |text| SourceFile::read(&text))
	})
}

fn unfit_list(view: &RepositoryView, draft: &Draft) -> Vec<MissingCheck> {
	draft
		.check_list
		.iter()
		.map(|check| MissingCheck {
			name: check.name.clone(),
			program_list: view.missing_program_list(
				preset(&check.name).and_then(|found| found.program),
				&check.text(),
			),
		})
		.filter(|missing| !missing.program_list.is_empty())
		.collect()
}

fn written(file: &Path, setting: &SettingFile, text: &str) -> Result<(), Failure> {
	let result: io::Result<()> = file
		.parent()
		.map_or(Ok(()), create_dir_all)
		.and_then(|()| OpenOptions::new().create_new(true).write(true).open(file))
		.and_then(|mut created| created.write_all(text.as_bytes()));
	result.map_err(|error| {
		if error.kind() == ErrorKind::AlreadyExists {
			already_there(setting)
		} else {
			Failure::at(&setting.path, &error)
		}
	})
}

fn written_place(
	argument: &InitArgument,
	host: &ProcessHost,
) -> Result<(ProjectPlace, SettingFile), Failure> {
	let directory = &host.caller.directory;
	let mut asked = host.setting_request(argument.config.as_deref());
	let place = ProjectPlace::around(host.capture, directory, &asked)?;
	let root_file = place.root.join(SettingFile::default().path);
	if root_file.symlink_metadata().is_ok() {
		asked.variable = None;
	}
	let setting = FoundSetting::named_file(&place, directory, &asked)?;
	Ok((place, setting))
}
