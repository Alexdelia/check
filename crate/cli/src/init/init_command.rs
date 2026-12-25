use std::ffi::OsStr;
use std::fs::OpenOptions;
use std::io::{self, ErrorKind, Write as _};
use std::path::{Path, PathBuf};

use app::Exit;
use setting::{FILE_NAME, initial_file, preset};
use shell::{ShellRequest, build_env};
use tree::plain_tree;
use ui::prose;
use ui::resource::{diagnostic, hinted_command, path};

use super::draft::{Draft, MissingCheck};
use super::hook_translation::translate_file;
use super::init_notice::{named_next, told};
use super::repository_view::RepositoryView;
use super::source_hook::SourceFile;
use crate::command::InitArgument;
use crate::failure::{Failure, Place};
use crate::process_host::ProcessHost;
use crate::project_root::ProjectRoot;
use crate::screen::Screen;

const FLAKE_CHECK_LIST: [&str; 2] = ["checks =", "checks."];
const FLAKE_NAME: &str = "flake.nix";
const NOTICE: &str = "building the dev shell, its PATH decides which presets fit";
const SHELL_KEY: &str = "init";
const SHELL_VARIABLE: &str = "CHECK_SHELL";
const SOURCE_NAME: &str = ".pre-commit-config.yaml";

pub(crate) fn init_command(
	argument: InitArgument,
	host: &ProcessHost,
	screen: &mut Screen<'_>,
) -> Result<Exit, Failure> {
	let root = ProjectRoot::find(host)?;
	let file = root.path.join(FILE_NAME);
	if !argument.print && file.symlink_metadata().is_ok() {
		return Err(already_there());
	}
	let mut view = RepositoryView {
		caller_path: host.caller.search_path(),
		path_list: listed(&root)?,
		root: root.path.clone(),
		search_path: host.caller.search_path(),
	};
	if proposed(&view).uses_nix {
		view.search_path = shell_path(argument, host, &root, screen)?;
	}
	let (draft, left_out_list) = drafted(&view);
	let text = draft.text();
	drop(view.loaded(&text)?);
	if argument.print {
		screen.text(&text)?;
	} else {
		written(&file, &text)?;
		screen.info(&[
			diagnostic(None, None, "wrote"),
			path::file(Path::new(FILE_NAME)),
		])?;
	}
	told(&draft, &left_out_list, screen)?;
	if !argument.print && !draft.check_list.is_empty() {
		named_next(screen)?;
	}
	Ok(Exit::Ok)
}

pub(crate) fn drafted(view: &RepositoryView) -> (Draft, Vec<MissingCheck>) {
	let mut draft = proposed(view);
	let left_out_list = left_out_list(view, &draft);
	for missing in &left_out_list {
		draft.remove(&missing.check.name);
	}
	if let Some(source) = view.text(Path::new(SOURCE_NAME)) {
		match SourceFile::read(&source) {
			Ok(found) => translate_file(&found, view, &mut draft),
			Err(cause) => draft.note(SOURCE_NAME, format!("not translated, {cause}")),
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
	(draft, left_out_list)
}

fn already_there() -> Failure {
	Failure::usage(format!(
		"{FILE_NAME} is already here, init never changes it"
	))
	.with_command(&["check", "init", "--print"])
}

fn holds_flake_check(flake: &str) -> bool {
	flake
		.lines()
		.map(str::trim_start)
		.any(|line| FLAKE_CHECK_LIST.iter().any(|start| line.starts_with(start)))
}

fn left_out_list(view: &RepositoryView, draft: &Draft) -> Vec<MissingCheck> {
	draft
		.check_list
		.iter()
		.map(|check| MissingCheck {
			check: check.clone(),
			program_list: view.missing_program_list(
				preset(&check.name).and_then(|found| found.program),
				&check.text(),
			),
		})
		.filter(|missing| !missing.program_list.is_empty())
		.collect()
}

fn listed(root: &ProjectRoot) -> Result<Vec<PathBuf>, Failure> {
	let tree = match &root.git {
		Some(git) => git.worktree_tree()?.tree,
		None => plain_tree(&root.path).map_err(|error| Failure::at(&root.path, &error))?,
	};
	Ok(tree.iter().map(|(path, _)| path.to_path_buf()).collect())
}

fn proposed(view: &RepositoryView) -> Draft {
	Draft::read(&initial_file(&view.path_reference_list(), &|path| {
		view.text(path)
	}))
}

fn shell_path(
	argument: InitArgument,
	host: &ProcessHost,
	root: &ProjectRoot,
	screen: &mut Screen<'_>,
) -> Result<Vec<PathBuf>, Failure> {
	let caller = &host.caller;
	let chosen = caller.variable(SHELL_VARIABLE).and_then(OsStr::to_str);
	if matches!(chosen, Some("inherit" | "off")) {
		return Ok(caller.search_path());
	}
	if !argument.print {
		screen.info(&[diagnostic(None, None, NOTICE)])?;
	}
	let common_folder = root
		.git
		.as_ref()
		.map_or(&*root.path, |git| git.common_dir());
	let repository = host.cache()?.repository(common_folder);
	let request = ShellRequest {
		attribute: None,
		built_after: None,
		directory: &repository.shell(),
		key: SHELL_KEY,
		root: &root.path,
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
		place: error.place.map(|place| Place {
			column: place.column,
			line: Some(place.line),
			path: place.path,
		}),
		..Failure::new(
			Exit::Code(1),
			format!(
				"the dev shell does not build: {message}",
				message = error.message
			),
		)
		.with_help(prose!(
			"fix it, or look at the PATH of this terminal: {}",
			hinted_command(&["env", "CHECK_SHELL=inherit", "check", "init"])
		))
	})
}

fn written(file: &Path, text: &str) -> Result<(), Failure> {
	let result: io::Result<()> = OpenOptions::new()
		.create_new(true)
		.write(true)
		.open(file)
		.and_then(|mut created| created.write_all(text.as_bytes()));
	result.map_err(|error| {
		if error.kind() == ErrorKind::AlreadyExists {
			already_there()
		} else {
			Failure::at(Path::new(FILE_NAME), &error)
		}
	})
}
