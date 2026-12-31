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
		"Shell the dev shell with the setting does not build: undefined variable x: ",
	);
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
