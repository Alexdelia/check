use std::fs;
use std::path::Path;

use setting::{NixSetting, ShellSetting, ShellSource, lenient_shell};

use crate::dev_shell::DevShell;
use crate::nix_store::is_inside;
use crate::open_error::OpenErrorKind;
use crate::project_reader::setting_text;
use crate::shell_origin::FLAKE_FILE;
use crate::{OpenError, ShellState, View};

const BUILD_HELP: &str =
	"inputsFrom = [ gate.shell ] in the dev shell, gate is check.lib.build { .. }";
const ROOT_HELP: &str = "write config = true below [shell] in check.toml";
const VARIABLE: &str = "CHECK_SHELL_CONFIG";

#[derive(Debug)]
pub(crate) enum GivenSetting {
	FromNix(NixSetting),
	InFile,
	Lost,
}

impl GivenSetting {
	pub(crate) fn of_base(dev_shell: &DevShell<'_>, view: &View<'_>, file: &Path) -> Self {
		let shell = lenient_shell(file, &|path| setting_text(view, path));
		if !shell.has_config {
			return Self::InFile;
		}
		let known = dev_shell
			.wanted(view, &shell)
			.ok()
			.flatten()
			.and_then(|wanted| dev_shell.cached(&wanted))
			.and_then(|env| read(&env.config?).ok());
		known.map_or(Self::Lost, Self::FromNix)
	}

	pub(crate) fn of_target(
		state: &ShellState,
		shell: &ShellSetting,
		store: &Path,
	) -> Result<Option<NixSetting>, OpenError> {
		let path = match state {
			ShellState::Ready(env) => env.config.as_deref(),
			ShellState::Absent(_) | ShellState::Failed(_) | ShellState::None => None,
		};
		if !shell.has_config {
			let is_flake = is_of_flake(shell);
			return match path {
				Some(_) if is_flake => Err(OpenError::setting(
					format!("the dev shell sets {VARIABLE}, and check.toml does not ask for it"),
					ROOT_HELP,
				)),
				Some(_) | None => Ok(None),
			};
		}
		let found = path.ok_or_else(|| lost(state))?;
		if !is_inside(store, found) {
			return Err(OpenError::setting(
				format!(
					"{VARIABLE} is {path}, not a file of the nix store",
					path = found.display()
				),
				BUILD_HELP,
			));
		}
		read(found).map(Some)
	}

	pub(crate) fn verify_flake(view: &View<'_>, shell: &ShellSetting) -> Result<(), OpenError> {
		let has_flake = view.listing.tree.contains(Path::new(FLAKE_FILE));
		if shell.has_config && is_of_flake(shell) && !has_flake {
			return Err(OpenError::setting(
				"config = true needs the dev shell of a flake, there is no flake.nix".to_owned(),
				"write flake.nix, or take config = true out",
			));
		}
		Ok(())
	}
}

const fn is_of_flake(shell: &ShellSetting) -> bool {
	matches!(&shell.source, Some(ShellSource::Nix(nix)) if nix.file.is_none())
}

fn lost(state: &ShellState) -> OpenError {
	match state {
		ShellState::Absent(absent) => without_program(&absent.program),
		ShellState::Failed(error) if error.is_absent => without_program("nix"),
		ShellState::Failed(error) => OpenError {
			column: error.place.as_ref().and_then(|place| place.column),
			help: error.help.as_deref().map(str::to_owned),
			line: error.place.as_ref().map(|place| place.line),
			path: error.place.as_ref().map(|place| place.path.clone()),
			..OpenError::new(
				OpenErrorKind::Shell,
				format!(
					"the dev shell with the setting does not build: {message}",
					message = error.message
				),
			)
		},
		ShellState::None => OpenError::setting(
			"the setting is written in nix, and CHECK_SHELL=off builds no dev shell".to_owned(),
			"leave CHECK_SHELL out",
		),
		ShellState::Ready(_) => {
			OpenError::setting(format!("the dev shell does not set {VARIABLE}"), BUILD_HELP)
		}
	}
}

fn read(path: &Path) -> Result<NixSetting, OpenError> {
	fs::read_to_string(path)
		.map(|text| NixSetting {
			path: path.to_path_buf(),
			text,
		})
		.map_err(|error| {
			OpenError::setting(
				format!(
					"cannot read {path}, the value of {VARIABLE}: {error}",
					path = path.display()
				),
				"check --force builds the dev shell again",
			)
		})
}

fn without_program(program: &str) -> OpenError {
	OpenError::new(
		OpenErrorKind::Program,
		format!("{program} not found, the setting is written in nix"),
	)
	.with_help("install nix: https://nixos.org/download")
}
