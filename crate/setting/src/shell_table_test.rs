use crate::test_support::sample_load::{failure_of, load_list};
use crate::{FILE_NAME, NixSource, ShellSetting, ShellSource};

fn setting(file_list: &[(&str, &str)]) -> ShellSetting {
	load_list(file_list).unwrap().shell
}

fn command(word_list: &[&str]) -> ShellSource {
	ShellSource::Command(word_list.iter().map(|word| (*word).to_owned()).collect())
}

fn nix(file: Option<&str>) -> ShellSource {
	ShellSource::Nix(NixSource {
		attribute: None,
		file: file.map(str::to_owned),
	})
}

#[test]
fn every_place_of_the_programs_can_be_named() {
	let source = |text: &str| {
		setting(&[
			(FILE_NAME, &format!("[shell]\n{text}\n")),
			("dx/shell.nix", "{ }"),
		])
		.source
	};

	assert_eq!(
		source("command = [\"mise\", \"exec\", \"--\"]\npass_env = [\"VAULT_*\"]"),
		Some(command(&["mise", "exec", "--"]))
	);
	assert_eq!(source("nix = true"), Some(nix(None)));
	assert_eq!(source("nix = \"flake.nix\""), Some(nix(None)));
	assert_eq!(
		source("nix = \"dx/shell.nix\""),
		Some(nix(Some("dx/shell.nix")))
	);
	assert_eq!(source("nix = false"), None);
	assert_eq!(
		source("nix = false\ncommand = [\"mise\"]"),
		Some(command(&["mise"]))
	);
}

#[test]
fn place_named_by_the_later_file_takes_the_one_of_the_extended_file() {
	let source = |own: &str, extended: &str| {
		let own_text = format!("extend = [\"base.toml\"]\n[shell]\n{own}\n");
		let extended_text = format!("[shell]\n{extended}\n");
		setting(&[(FILE_NAME, &own_text), ("base.toml", &extended_text)]).source
	};

	assert_eq!(
		source("command = [\"mise\"]", "nix = true\nattribute = \"ci\""),
		Some(command(&["mise"]))
	);
	assert_eq!(
		source("nix = true", "command = [\"mise\"]"),
		Some(nix(None))
	);
	assert_eq!(
		source("pass_env = [\"A\"]", "command = [\"mise\"]"),
		Some(command(&["mise"]))
	);
}

#[test]
fn wrong_table_is_told_with_its_repair() {
	let shown = [
		"command = [\"mise\"]\nnix = true",
		"command = [\"mise\"]\nattribute = \"ci\"",
		"command = [\"mise\"]\nconfig = true",
		"command = \"mise exec --\"",
		"command = []",
		"command = [\" \"]",
		"config = true",
		"nix = \"dx/shell.nix\"\nconfig = true",
		"nix = \"dx/flake.nix\"",
		"nix = \"dx/shel.nix\"",
		"nix = \"../shell.nix\"",
		"nix = \"\"",
		"nix = 1",
		"pass_env = [\"A\"]",
		"nix = false\nconfig = true",
	]
	.map(|text| {
		let file = format!("[shell]\n{text}\n");
		let error = failure_of(&[(FILE_NAME, &file), ("dx/shell.nix", "{ }")]);
		format!("{text}\n=> {error}")
	})
	.join("\n\n");

	insta::assert_snapshot!(shown);
}
