use crate::test_support::bench::Bench;
use crate::test_support::outcome::ready;

const CONTAINER: &str = "#!/usr/bin/with-contenv bash\n";
const NIX: &str = "#!/usr/bin/env nix-shell\n#!nix-shell -i bash\n";
const SHELL: &str = "#!/bin/sh\n";

fn warning_list(setting: &str, file_list: &[(&str, &str)], full: bool) -> Vec<String> {
	let mut bench = Bench::new(setting, file_list);
	bench.option.full = full;
	bench.plan().warning_list
}

#[test]
fn script_outside_of_the_named_folders_is_told() {
	let file_list = [
		("bin/a b", SHELL),
		("bin/tool", SHELL),
		("src/a.sh", ""),
		("src/run", SHELL),
		("note", "text"),
	];
	let setting = "[check.shellcheck]\nfile = [\"src/**/*.sh\"]\n";
	let told = "check.shellcheck: 2 scripts outside of 'file', not judged: bin/a b, bin/tool; 'file' or 'exclude' can name them";

	assert_eq!(warning_list(setting, &file_list, true), [told]);
	for quiet in [
		"[check.shellcheck]\nfile = [\"*.sh\"]\n",
		"[check.shellcheck]\nexclude = [\"bin\"]\nfile = [\"src/**/*.sh\"]\n",
		"[check.shellcheck]\nfile = [\"src/**/*.sh\"]\n[check.other]\npreset = \"shellcheck\"\nfile = [\"bin/*\"]\n",
		"exclude = [\"bin\"]\n[check.shellcheck]\nfile = [\"src/**/*.sh\"]\n",
	] {
		assert_eq!(warning_list(quiet, &file_list, true), [""; 0], "{quiet}");
	}
}

#[test]
fn script_whose_shell_hides_behind_a_launcher_is_told() {
	let file_list = [
		("contenv", CONTAINER),
		(
			"known",
			"#!/usr/bin/with-contenv bash\n# shellcheck shell=bash\n",
		),
		("nix-script", NIX),
		(
			"python",
			"#!/usr/bin/env nix-shell\n#!nix-shell -i python3\n",
		),
	];

	assert_eq!(
		warning_list("preset = [\"shellcheck\"]\n", &file_list, true),
		[
			"check.shellcheck: 2 scripts with an unknown shell in the first line, not judged: contenv, nix-script; add '# shellcheck shell=bash' below the first line, or name them in 'exclude'"
		]
	);
	assert_eq!(
		warning_list("preset = [\"ruff\"]\n", &file_list, true),
		[
			"check.ruff: 1 script with an unknown program in the first line, not judged: python; 'file' or 'exclude' can name it"
		]
	);
	assert_eq!(
		warning_list("preset = [\"shfmt\"]\n", &file_list, true),
		[
			"check.shfmt: 3 scripts with an unknown shell in the first line, not judged: contenv, known, nix-script; 'file' or 'exclude' can name them"
		]
	);
}

#[test]
fn script_nobody_touched_is_told_by_a_whole_run_only() {
	let mut bench = Bench::new(
		"preset = [\"shellcheck\"]\n",
		&[("one", CONTAINER), ("two", CONTAINER)],
	);
	bench.as_base();
	bench.disk.write("two", NIX);

	let warning_list = bench.plan().warning_list;

	assert_eq!(warning_list.len(), 1);
	assert!(
		warning_list[0].contains("1 script with"),
		"{warning_list:?}"
	);
	assert!(warning_list[0].contains(": two;"), "{warning_list:?}");
}

#[test]
fn first_5_of_many_scripts_are_named() {
	let file_list = ["a", "b", "c", "d", "e", "f", "g"].map(|name| (name, CONTAINER));

	let warning_list = warning_list("preset = [\"shellcheck\"]\n", &file_list, true);

	assert!(
		warning_list[0].contains(" 7 scripts with "),
		"{warning_list:?}"
	);
	assert!(
		warning_list[0].contains("not judged: a, b, c, d, e +2;"),
		"{warning_list:?}"
	);
}

#[test]
fn zsh_file_with_a_directive_is_judged_by_shellcheck_only() {
	let directive = "# shellcheck shell=bash\n";
	let zsh = format!("#!/bin/zsh\n{directive}");
	let bench = Bench::new(
		"preset = [\"shellcheck\", \"shfmt\"]\n",
		&[
			(".zshrc", directive),
			(".zlogin", directive),
			(".zlogout", directive),
			(".zprofile", directive),
			("tool", "#!/bin/sh\n# shellcheck shell=bash\n"),
			("dot_zshrc", directive),
			("zprofile", directive),
			("zsh-tool", &zsh),
			("zsh/alias", directive),
			("zshrc", directive),
		],
	);
	let plan = bench.plan();
	let run_list = |name: &str| -> Vec<String> {
		ready(&plan, name)
			.run_list
			.iter()
			.filter_map(|unit| Some(unit.subject.path()?.display().to_string()))
			.collect()
	};

	assert_eq!(run_list("shellcheck").len(), 10);
	assert_eq!(run_list("shfmt"), ["tool"]);
	assert_eq!(plan.warning_list, [""; 0]);
}

#[test]
fn script_of_another_language_is_not_told() {
	let file_list = [
		("git", "#!/usr/bin/env -S git push\n"),
		("mongo", "#!/usr/bin/env mongosh\n"),
		("scheme", "#!/usr/bin/env gosh\n"),
	];

	assert_eq!(
		warning_list("preset = [\"shellcheck\"]\n", &file_list, true),
		[""; 0]
	);
}
