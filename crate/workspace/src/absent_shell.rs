use std::env::split_paths;
use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use environment::Caller;
use shell::{ShellError, ShellOrigin, has_nix};

use crate::View;
use crate::shell_origin::{FLAKE_FILE, needed_by};

const EXECUTE_BIT_SET: u32 = 0o111;
const HELP: &str = "CHECK_SHELL=off check --full judges with the programs of this machine";
const NIX: &str = "nix";
const NO_LIST: [&str; 3] = ["", "0", "false"];
const PATH_SEPARATOR: char = '/';
const SEARCH_PATH: &str = "PATH";
const SERVER_VARIABLE: &str = "CI";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AbsentShell {
	pub needed_by: String,
	pub program: String,
}

impl AbsentShell {
	pub(crate) fn error(&self, is_full: bool) -> ShellError {
		let reason = if is_full { "" } else { " (CI is set)" };
		let error = ShellError::new(&format!(
			"{program} not found, {needed_by} needs it{reason}",
			needed_by = self.needed_by,
			program = self.program
		));
		ShellError {
			is_absent: true,
			..error.with_help(HELP)
		}
	}

	pub(crate) fn of(origin: ShellOrigin<'_>, view: &View<'_>, caller: &Caller) -> Option<Self> {
		let program = match origin {
			ShellOrigin::Command(word_list) => word_list
				.first()
				.filter(|word| is_absent_word(word, caller))?,
			ShellOrigin::Flake(_) if !view.listing.tree.contains(Path::new(FLAKE_FILE)) => {
				return None;
			}
			ShellOrigin::Flake(_) | ShellOrigin::NixFile(..) => {
				if has_nix(&|name| caller.searched(name)) {
					return None;
				}
				NIX
			}
		};
		Some(Self {
			needed_by: needed_by(origin),
			program: program.to_owned(),
		})
	}
}

fn is_absent_word(word: &str, caller: &Caller) -> bool {
	if word.contains(PATH_SEPARATOR) {
		return Path::new(word).is_absolute() && !is_program(Path::new(word));
	}
	let folder_list: Vec<PathBuf> = caller
		.searched(SEARCH_PATH)
		.map_or_default(|value| split_paths(&value).collect());
	!folder_list
		.iter()
		.filter(|folder| folder.is_absolute())
		.any(|folder| is_program(&folder.join(word)))
}

pub(crate) fn is_on_a_server(caller: &Caller) -> bool {
	caller
		.variable(SERVER_VARIABLE)
		.is_some_and(|value| NO_LIST.iter().all(|no| value != *no))
}

pub(crate) fn is_program(path: &Path) -> bool {
	fs::metadata(path).is_ok_and(|metadata| {
		metadata.is_file() && metadata.permissions().mode() & EXECUTE_BIT_SET != 0
	})
}
