use std::path::Path;

use crate::mentioned_file::is_word;
use crate::named_file::is_nix;

const NAME_LIST: [&str; 14] = [
	".envrc",
	".fvmrc",
	".miserc.toml",
	".python-version",
	".node-version",
	".tool-versions",
	"Pipfile",
	"environment.yaml",
	"environment.yml",
	"hatch.toml",
	"pdm.toml",
	"poetry.toml",
	"pyproject.toml",
	"uv.toml",
];
const PREFIX_LIST: [&str; 7] = [
	".env",
	".mise",
	"devbox.",
	"devenv.",
	"mise.",
	"pixi.",
	"rust-toolchain",
];
const LOCK_ENDING_LIST: [&str; 5] = [
	".lock",
	"-lock.json",
	"-lock.toml",
	"-lock.yaml",
	"-lock.yml",
];
const LIBRARY_LOCK_LIST: [&str; 2] = ["Cargo.lock", "pubspec.lock"];
const TOOL_FOLDER_LIST: [&str; 5] = [".config", ".devenv", ".flox", ".mise", "mise"];

pub(crate) fn is_definition(word_list: &[String], path: &Path) -> bool {
	let name = path.file_name().unwrap_or_default().to_string_lossy();
	NAME_LIST.iter().any(|known| name == *known)
		|| PREFIX_LIST.iter().any(|prefix| name.starts_with(prefix))
		|| TOOL_FOLDER_LIST
			.iter()
			.any(|folder| path.starts_with(folder))
		|| is_lock(&name)
		|| is_requirement(&name)
		|| is_nix(path)
		|| is_word(word_list, path)
}

fn is_lock(name: &str) -> bool {
	let is_ending = LOCK_ENDING_LIST.iter().any(|ending| name.ends_with(ending));
	(is_ending || name.contains(".lock.")) && !LIBRARY_LOCK_LIST.contains(&name)
}

pub(crate) fn is_requirement(name: &str) -> bool {
	name.strip_suffix(".txt")
		.is_some_and(|stem| stem.starts_with("requirements"))
}
