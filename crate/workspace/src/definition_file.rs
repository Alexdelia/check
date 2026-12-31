use std::path::Path;

use crate::named_file::is_nix;

const NAME_LIST: [&str; 11] = [
	".envrc",
	".miserc.toml",
	".python-version",
	".node-version",
	".tool-versions",
	"conda-lock.yml",
	"environment.yaml",
	"environment.yml",
	"flake.lock",
	"pyproject.toml",
	"pixi.lock",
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
const TOOL_FOLDER_LIST: [&str; 5] = [".config", ".devenv", ".flox", ".mise", "mise"];

pub(crate) fn is_definition(word_list: &[String], path: &Path) -> bool {
	let name = path.file_name().unwrap_or_default().to_string_lossy();
	NAME_LIST.iter().any(|known| name == *known)
		|| PREFIX_LIST.iter().any(|prefix| name.starts_with(prefix))
		|| TOOL_FOLDER_LIST
			.iter()
			.any(|folder| path.starts_with(folder))
		|| is_nix(path)
		|| word_list
			.iter()
			.any(|word| path == Path::new(word.trim_start_matches("./")))
}
