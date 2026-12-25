use std::path::Path;

use crate::file_name::file_name;
use crate::locator::Locator;
use crate::violation::Violation;
use crate::word::is_word_char;

const EXTENSION_LIST: [&[u8]; 4] = [b".js", b".mjs", b".cjs", b".jsx"];
const FILE_NAME_LIST: [&[u8]; 8] = [
	b"package.json",
	b"package-lock.json",
	b"npm-shrinkwrap.json",
	b"yarn.lock",
	b"pnpm-lock.yaml",
	b"bun.lock",
	b"bun.lockb",
	b"bunfig.toml",
];
const MODULE_DIRECTORY: &[u8] = b"node_modules";
const WORD_PREFIX_LIST: [&str; 5] = ["nodejs", "nodePackages", "node2nix", "yarn", "corepack"];

pub(crate) fn judge(path: &Path, content: &[u8]) -> Vec<Violation> {
	if is_node_path(path) {
		return vec![Violation::on_line(1, "node file")];
	}
	if !file_name(path).to_ascii_lowercase().ends_with(b".nix") {
		return Vec::new();
	}
	let mut locator = Locator::new(content);
	word_list(content)
		.filter(|entry| is_node_word(entry.1))
		.map(|(offset, word)| Violation::at(locator.locate(offset), format!("node tool `{word}`")))
		.collect()
}

fn is_node_path(path: &Path) -> bool {
	let name = file_name(path).to_ascii_lowercase();
	let in_module_directory = path.parent().is_some_and(|parent| {
		parent.iter().any(|component| {
			component
				.as_encoded_bytes()
				.eq_ignore_ascii_case(MODULE_DIRECTORY)
		})
	});
	in_module_directory
		|| FILE_NAME_LIST.contains(&name.as_slice())
		|| EXTENSION_LIST
			.iter()
			.any(|extension| name.ends_with(extension))
}

fn word_list(content: &[u8]) -> impl Iterator<Item = (usize, &str)> {
	let mut start = 0_usize;
	content.utf8_chunks().flat_map(move |chunk| {
		let chunk_start = start;
		start = start
			.saturating_add(chunk.valid().len())
			.saturating_add(chunk.invalid().len());
		let mut word_start = chunk_start;
		chunk
			.valid()
			.split_inclusive(|character| !is_word_char(character))
			.map(move |piece| {
				let offset = word_start;
				word_start = word_start.saturating_add(piece.len());
				(offset, piece.trim_end_matches(|last| !is_word_char(last)))
			})
	})
}

fn is_node_word(word: &str) -> bool {
	word == "bun"
		|| word.contains("npm")
		|| word.contains("Npm")
		|| WORD_PREFIX_LIST
			.iter()
			.any(|prefix| word.starts_with(prefix))
		|| word
			.strip_prefix("bun_")
			.is_some_and(|version| !version.is_empty())
}
