use std::path::Path;

use crate::file_name::file_name;

const DEVELOPMENT_CONTAINER_NAME_LIST: [&[u8]; 2] = [b".devcontainer.json", b"devcontainer.json"];
const EDITOR_FOLDER: &str = ".vscode";
const NAME_LIST: [(&[u8], DocumentKind); 12] = [
	(b".ansible-lint", DocumentKind::Yaml),
	(b".clang-format", DocumentKind::Yaml),
	(b".clang-tidy", DocumentKind::Yaml),
	(b".salt-lint", DocumentKind::Yaml),
	(b".yamllint", DocumentKind::Yaml),
	(b"Cargo.lock", DocumentKind::Toml),
	(b"Pipfile", DocumentKind::Toml),
	(b"Pipfile.lock", DocumentKind::Json),
	(b"flake.lock", DocumentKind::Json),
	(b"pdm.lock", DocumentKind::Toml),
	(b"poetry.lock", DocumentKind::Toml),
	(b"uv.lock", DocumentKind::Toml),
];
const SUFFIX_LIST: [(&[u8], DocumentKind); 9] = [
	(b".cff", DocumentKind::Yaml),
	(b".geojson", DocumentKind::Json),
	(b".ipynb", DocumentKind::Json),
	(b".json", DocumentKind::Json),
	(b".jsonld", DocumentKind::Json),
	(b".toml", DocumentKind::Toml),
	(b".webmanifest", DocumentKind::Json),
	(b".yaml", DocumentKind::Yaml),
	(b".yml", DocumentKind::Yaml),
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum DocumentKind {
	Json,
	Toml,
	Yaml,
}

impl DocumentKind {
	pub(crate) fn of(path: &Path) -> Option<Self> {
		let name = file_name(path);
		NAME_LIST
			.iter()
			.find(|(known, _)| *known == name)
			.or_else(|| {
				SUFFIX_LIST
					.iter()
					.find(|(suffix, _)| name.ends_with(suffix))
			})
			.map(|(_, kind)| *kind)
			.filter(|kind| *kind != Self::Json || !allows_comment(path, name))
	}
}

fn allows_comment(path: &Path, name: &[u8]) -> bool {
	let in_editor_folder = path
		.parent()
		.and_then(Path::file_name)
		.is_some_and(|folder| folder == EDITOR_FOLDER);
	in_editor_folder
		|| DEVELOPMENT_CONTAINER_NAME_LIST.contains(&name)
		|| name.starts_with(b"tsconfig")
}
