use std::path::{Path, PathBuf};

use crate::FILE_NAME;
use crate::test_support::sample_load::load_repository;

const PRESET_LIST: [(&str, &str, &str); 5] = [
	("hadolint", ".hadolint.yaml", "ignored: []\n"),
	("statix", "statix.toml", "disabled = []\n"),
	("taplo-format", ".taplo.toml", ""),
	("yamlfmt", ".yamlfmt", ""),
	("yamllint", ".yamllint", "rules: {}\n"),
];

fn start_of(preset: &str, line: &str, file_list: &[(&str, &str)]) -> PathBuf {
	let setting = format!("[check.{preset}]\n{line}\n");
	let given = [
		(FILE_NAME, setting.as_str()),
		("dx/given", ""),
		("two/a", ""),
	];
	let project = load_repository(&[&given, file_list].concat()).unwrap();
	project.check_list[0]
		.folder_of(Path::new("one/deep/a"))
		.to_path_buf()
}

#[test]
fn tool_starts_in_the_outermost_folder_with_its_configuration() {
	for (preset, name, text) in PRESET_LIST {
		let (above, below) = (format!("one/{name}"), format!("one/deep/{name}"));
		let both = [(above.as_str(), text), (below.as_str(), text)];
		assert_eq!(start_of(preset, "", &both), Path::new("one"), "{preset}");
		let root = [(name, text), (above.as_str(), text)];
		assert_eq!(start_of(preset, "", &root), Path::new(""), "{preset}");
		assert_eq!(start_of(preset, "", &[]), Path::new(""), "{preset}");
	}
}

#[test]
fn tool_with_a_given_configuration_starts_in_the_root() {
	for (preset, name, text) in PRESET_LIST {
		let below = format!("one/{name}");
		let file_list = [(below.as_str(), text)];
		for line in [
			"config = \"dx/given\"",
			"argument = [\"-x\", \"dx/given\"]",
			"argument = [\"--other=./dx/given\"]",
			"argument = [\"{root}/dx/given\"]",
			"argument = [\"dx\"]",
			"env = { TOOL_CONFIG = \"{root}/dx/given\" }",
		] {
			assert_eq!(
				start_of(preset, line, &file_list),
				Path::new(""),
				"{preset} {line}"
			);
		}
		for line in [
			"argument = [\"--strict\", \"\", \".\", \"dx/gone\", \"/dx/given\", \"d\"]",
			"env = { A = \"1\" }",
		] {
			assert_eq!(
				start_of(preset, line, &file_list),
				Path::new("one"),
				"{preset} {line}"
			);
		}
	}
}

#[test]
fn every_spelling_of_the_option_gives_a_configuration() {
	for (preset, name, word_list) in [
		(
			"hadolint",
			".hadolint.yaml",
			&["--config", "-c", "-cx", "--config=x"][..],
		),
		("statix", "statix.toml", &["--config", "-c"]),
		(
			"taplo-format",
			"taplo.toml",
			&["--config", "-c", "--config=x"],
		),
		("yamlfmt", ".yamlfmt", &["-conf", "--conf", "-conf=x"]),
		(
			"yamllint",
			".yamllint",
			&["--config-file", "-c", "-d", "--config-data={}", "-d{}"],
		),
	] {
		let below = format!("one/{name}");
		for word in word_list {
			assert_eq!(
				start_of(
					preset,
					&format!("argument = [\"{word}\"]"),
					&[(below.as_str(), "")]
				),
				Path::new(""),
				"{preset} {word}"
			);
		}
	}
	let below = [("one/.yamllint", "")];
	assert_eq!(
		start_of("yamllint", "argument = [\"--config-other\"]", &below),
		Path::new("one")
	);
	assert_eq!(
		start_of(
			"yamllint",
			"argument = [\"-c\", \"x\"]\ndirectory = \"two\"",
			&below
		),
		Path::new("two")
	);
}
