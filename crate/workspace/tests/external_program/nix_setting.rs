use std::fs;

use workspace::{BaseDefinition, FoundSetting};

use crate::sandbox::{Sandbox, name_list, staged, worktree};

const FLAKE: &str = "export CHECK_SHELL_CONFIG=\"$store/$(cksum <setting.nix | tr ' ' -)-check.toml\"\nmkdir --parents \"$store\"\ncp setting.nix \"$CHECK_SHELL_CONFIG\"";
const PLAIN_ROOT: &str = "[shell]\nnix = true\n\n[check.a]\ncommand = [\"true\"]\n";
const ROOT: &str = "[shell]\nnix = true\nconfig = true\n";

fn sandbox(root: &str, behavior: &str) -> Sandbox {
	let sandbox = Sandbox::with_shell("");
	sandbox.nix(&format!(
		"store='{store}'\n{behavior}",
		store = sandbox.path("store").display()
	));
	sandbox.write("check.toml", root);
	sandbox.write("setting.nix", "[check.a]\ncommand = [\"true\"]\n");
	sandbox.commit("nix");
	sandbox
}

fn assert_told(sandbox: &Sandbox, expected: &str) {
	let error = sandbox.error(&worktree());
	let shown = format!(
		"{kind:?} {place}{error}: {help}",
		help = error.help.as_deref().unwrap_or_default(),
		kind = error.kind,
		place = error.path.as_ref().map_or_else(String::new, |path| format!(
			"{path}: ",
			path = path.display()
		))
	)
	.replace(sandbox.path("").to_str().unwrap(), "TOP/");
	assert!(shown.starts_with(expected), "{shown}");
}

#[test]
fn shell_that_gives_no_setting_is_told() {
	assert_told(
		&sandbox(ROOT, ""),
		"Setting the dev shell does not set CHECK_SHELL_CONFIG: inputsFrom = [ gate.shell ] in the dev shell, gate is check.lib.build { .. }",
	);
}

#[test]
fn setting_that_nobody_asks_for_is_told() {
	assert_told(
		&sandbox(PLAIN_ROOT, FLAKE),
		"Setting the dev shell sets CHECK_SHELL_CONFIG, and check.toml does not ask for it: write config = true below [shell] in check.toml",
	);
}

#[test]
fn setting_of_an_inherited_shell_or_a_command_is_never_passed_over() {
	let mut inherited = sandbox("", "");
	inherited.write("check.toml", "minimum_version = \"0.1.0\"\n");
	inherited.set("CHECK_SHELL", "inherit");
	drop(inherited.ready(&worktree()));
	inherited.set("CHECK_SHELL_CONFIG", inherited.path("store/check.toml"));
	assert_told(
		&inherited,
		"Setting the environment holds CHECK_SHELL_CONFIG, and check.toml does not ask for it: write nix = true and config = true below [shell] in check.toml",
	);

	let extended = sandbox("extend = [\"base.toml\"]\n", FLAKE);
	extended.write("base.toml", PLAIN_ROOT);
	assert_told(
		&extended,
		"Setting the dev shell sets CHECK_SHELL_CONFIG, and check.toml does not ask for it",
	);

	extended.write("base.toml", ROOT);
	assert_told(&extended, "Setting base.toml: ");

	let nix_file = sandbox("[shell]\nnix = \"shell.nix\"\n", FLAKE);
	nix_file.write("shell.nix", "{ }");
	assert_told(
		&nix_file,
		"Setting [shell] sets CHECK_SHELL_CONFIG, and check.toml does not ask for it",
	);
}

#[test]
fn check_in_both_places_is_told() {
	assert_told(
		&sandbox(&format!("{ROOT}[check.typos]\n"), FLAKE),
		"Setting check.toml: 2 settings: config = true takes the one written in nix, 'check' stands here: move 'check' into the setting of the flake, or take config = true out",
	);
}

#[test]
fn setting_outside_of_the_store_is_told() {
	assert_told(
		&sandbox(ROOT, "export CHECK_SHELL_CONFIG=/tmp/check.toml"),
		"Setting CHECK_SHELL_CONFIG is /tmp/check.toml, not a file of the nix store: inputsFrom = [ gate.shell ] in the dev shell, gate is check.lib.build { .. }",
	);
}

#[test]
fn setting_that_is_gone_is_told() {
	assert_told(
		&sandbox(ROOT, "export CHECK_SHELL_CONFIG=\"$store/gone-check.toml\""),
		"Setting cannot read TOP/store/gone-check.toml, the value of CHECK_SHELL_CONFIG: No such file or directory (os error 2): check --force builds the dev shell again",
	);
}

#[test]
fn flake_that_does_not_build_is_told() {
	assert_told(
		&sandbox(ROOT, "echo 'error: undefined variable x' >&2; exit 1"),
		"Setting the dev shell with the setting does not build: undefined variable x: ",
	);
}

#[test]
fn cause_of_a_flake_that_does_not_build_is_shown_and_logged() {
	let sandbox = sandbox(
		ROOT,
		"printf '%s\\n' \"error: cannot build 'own-tool.drv'\" '       Last 1 log lines:' '       > important cause' >&2; exit 1",
	);
	let error = sandbox.error(&worktree());
	let cause = error.cause.as_ref().unwrap();
	assert!(
		cause
			.detail_list
			.iter()
			.any(|line| line == "> important cause"),
		"{error:?}"
	);
	let log = fs::read_to_string(cause.log.as_ref().unwrap()).unwrap();
	assert!(log.contains("important cause"), "{log}");
}

#[test]
fn shell_turned_off_is_told() {
	let mut off = sandbox(ROOT, FLAKE);
	off.set("CHECK_SHELL", "off");
	assert_told(
		&off,
		"Setting the setting is written in nix, and CHECK_SHELL=off builds no dev shell: leave CHECK_SHELL out",
	);
}

#[test]
fn machine_without_nix_is_told() {
	let mut without_nix = sandbox(ROOT, FLAKE);
	let folder = without_nix.path("only");
	fs::create_dir_all(&folder).unwrap();
	without_nix.set("PATH", &folder);
	assert_told(
		&without_nix,
		"Program nix not found, the setting is written in nix: install nix: https://nixos.org/download",
	);
}

#[test]
fn mistake_in_the_setting_names_the_key() {
	let sandbox = sandbox(ROOT, FLAKE);
	sandbox.write("setting.nix", "[check.typos]\narguments = [\"--x\"]\n");
	assert_told(
		&sandbox,
		"Setting check.typos.arguments: unknown key 'arguments': did you mean 'argument'?",
	);
}

#[test]
fn each_tree_is_judged_by_its_own_setting() {
	let sandbox = sandbox(ROOT, FLAKE);
	sandbox.write("setting.nix", "[check.b]\ncommand = [\"true\"]\n");
	sandbox.run(&["add", "setting.nix"]);
	sandbox.write("setting.nix", "[check.c]\ncommand = [\"true\"]\n");

	assert_eq!(name_list(&sandbox.ready(&staged())), ["b"]);
	let disk = sandbox.ready(&worktree());
	assert_eq!(name_list(&disk), ["c"]);
	assert!(disk.project.shell.has_config);
	let found = sandbox
		.with_host(|host| FoundSetting::opened(host, &worktree()))
		.unwrap();
	assert_eq!(found.project.check_list[0].name, "c");
}

#[test]
fn setting_of_the_base_is_the_one_its_own_shell_gave() {
	let known = sandbox(ROOT, FLAKE);
	assert_eq!(name_list(&known.ready(&worktree())), ["a"]);
	let unknown = sandbox(ROOT, FLAKE);
	for sandbox in [&known, &unknown] {
		sandbox.run(&["switch", "--quiet", "--create", "topic"]);
		sandbox.write("setting.nix", "[check.a]\ncommand = [\"false\"]\n");
		sandbox.commit("topic");
	}

	let base = |sandbox: &Sandbox| sandbox.ready(&worktree()).base.unwrap().definition;
	let BaseDefinition::Changed(definition_map) = base(&known) else {
		panic!("the setting of the base is not known");
	};
	assert!(definition_map["a"].contains("true"), "{definition_map:?}");
	assert_eq!(base(&unknown), BaseDefinition::Unknown);
}

#[test]
fn setting_without_a_flake_is_told() {
	let sandbox = sandbox(ROOT, FLAKE);
	fs::rename(
		sandbox.root.join("flake.nix"),
		sandbox.root.join("shell.nix"),
	)
	.unwrap();
	assert_told(
		&sandbox,
		"Setting config = true needs the dev shell of a flake, there is no flake.nix: write flake.nix, or take config = true out",
	);
}

#[test]
fn setting_from_a_source_that_is_no_flake_is_refused() {
	for source in ["command = [\"true\", \"--\"]", "nix = \"shell.nix\""] {
		let sandbox = sandbox(ROOT, FLAKE);
		sandbox.write("shell.nix", "{ }");
		sandbox.write(
			"check.toml",
			&format!("[shell]\n{source}\n\nconfig = true\n"),
		);
		assert_told(
			&sandbox,
			"Setting check.toml: config = true needs the dev shell of a flake: nix = true, or write the checks in this file",
		);
	}
}
