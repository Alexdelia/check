use crate::test_support::translated_hook::translated_from;

const BIOME: &str = "biomejs/pre-commit";
const FILE_LIST: [(&str, &str); 5] = [
	("a.json", "{}\n"),
	("a.md", ""),
	("a.py", ""),
	("a.yaml", ""),
	("doc/b.md", ""),
];
const RUFF: &str = "astral-sh/ruff-pre-commit";

fn note_list(origin: &str, revision: &str, hook: &str) -> Vec<String> {
	translated_from(
		&format!("https://github.com/{origin}\n  rev: {revision}"),
		&format!("  - {hook}\n"),
		&FILE_LIST,
		&["biome", "ruff"],
	)
	.note_list
}

#[test]
fn file_only_a_later_version_of_the_hook_is_given_is_told() {
	for (origin, revision, hook, wanted) in [
		(RUFF, "v0.16.5", "{id: ruff-format}", "a.md, doc/b.md"),
		(
			RUFF,
			"v0.17.8",
			"{id: ruff-format, files: ^doc/}",
			"doc/b.md",
		),
		(
			RUFF,
			"v1.0",
			"{id: ruff-format, types: [file]}",
			"a.md, doc/b.md",
		),
		(
			RUFF,
			"0a1b2c3d4e5f60718293a4b5c6d7e8f901234567",
			"{id: ruff-format, exclude: ^doc/}",
			"a.md",
		),
		(
			BIOME,
			"v2.6.3",
			"{id: biome-check}",
			"a.md, a.yaml, doc/b.md, .pre-commit-config.yaml",
		),
		(
			BIOME,
			"main",
			"{id: biome-format, exclude: md$}",
			"a.yaml, .pre-commit-config.yaml",
		),
	] {
		let found = note_list(origin, revision, hook);
		let id = hook.split([' ', ',', '}']).nth(1).unwrap();
		assert_eq!(
			found,
			[format!(
				"{id}: pre-commit gives it files that its preset judges only when `file` names them: {wanted}"
			)],
			"{revision}: {hook}"
		);
	}
}

#[test]
fn file_the_hook_is_not_given_is_not_told() {
	for (origin, revision, hook) in [
		(RUFF, "v0.16.4", "{id: ruff-format}"),
		(RUFF, "v0.0.291", "{id: ruff-format}"),
		(RUFF, "v0.17.8", "{id: ruff-format, types: [python]}"),
		(RUFF, "v0.17.8", "{id: ruff-check}"),
		(RUFF, "v0.17.8", "{id: ruff-format, exclude: md$}"),
		(BIOME, "v2.6.2", "{id: biome-check}"),
		(BIOME, "v2.0.0-beta.5", "{id: biome-check}"),
		("nextgis/nextgisweb_githook", "1.0.0", "{id: ruff-format}"),
	] {
		assert_eq!(
			note_list(origin, revision, hook),
			[""; 0],
			"{revision}: {hook}"
		);
	}
}
