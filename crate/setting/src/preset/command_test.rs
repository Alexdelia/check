use crate::preset::test_support::{Request, argv};
use crate::preset_list;

const WITHOUT_ARGUMENT: [&str; 14] = [
	"ascii-only",
	"commit-message",
	"file-size",
	"final-newline",
	"large-file",
	"merge-conflict",
	"no-comment",
	"no-lint-suppression",
	"no-node",
	"no-unsafe",
	"pattern",
	"private-key",
	"syntax",
	"trailing-space",
];

#[test]
fn argument_is_used_by_every_tool_and_ignored_by_policies() {
	for preset in preset_list() {
		let request = Request::default().with_required(preset);
		let plain = request.build(preset.name);
		let tuned = request.argument(&["--given"]).build(preset.name);

		assert_eq!(
			plain == tuned,
			WITHOUT_ARGUMENT.contains(&preset.name),
			"{name}",
			name = preset.name
		);
	}
}

#[test]
fn argument_replaces_the_default_and_keeps_the_machine_format() {
	let command = Request::default()
		.argument(&["--package", "app"])
		.command("clippy");

	assert_eq!(
		command.argv.join(" "),
		"cargo clippy --locked --message-format=json --package app {variant} -- --deny warnings"
	);
	assert_eq!(
		command.fix.unwrap().join(" "),
		"cargo clippy --locked --fix --allow-dirty --allow-staged --allow-no-vcs --package app -- --deny warnings"
	);
}

#[test]
fn clippy_lint_comes_after_the_default_level() {
	let command = Request::default()
		.option("lint", vec!["--allow", "clippy::todo"])
		.command("clippy");

	assert!(
		command
			.argv
			.join(" ")
			.ends_with("-- --deny warnings --allow clippy::todo")
	);
	assert!(
		command
			.fix
			.unwrap()
			.join(" ")
			.ends_with("-- --deny warnings --allow clippy::todo")
	);
}

#[test]
fn argument_comes_before_the_files_and_the_stdin_marker() {
	let request = Request::default().argument(&["--given"]);

	for (name, end) in [
		("deadnix", ["--given", "--"]),
		("ruff", ["json", "--given"]),
		("ruff-format", ["--given", "-"]),
		("shfmt", ["--given", "--"]),
		("deny", ["licenses", "sources"]),
	] {
		let kind = request.build(name).unwrap();

		assert!(argv(kind).unwrap().ends_with(&end.map(str::to_owned)));
	}
}

#[test]
fn deny_and_advisory_judge_different_things() {
	let deny = Request::default().command("deny");
	let advisory = Request::default().command("advisory");

	assert!(deny.argv.contains(&"--offline".to_owned()));
	assert!(!advisory.argv.contains(&"--offline".to_owned()));
	assert_eq!(
		deny.finding_exit_list,
		[2_i32, 4_i32, 6_i32, 8_i32, 10_i32, 12_i32, 14_i32]
	);
	assert_eq!(advisory.finding_exit_list, [1_i32]);
}

#[test]
fn nix_build_names_every_attribute_last() {
	let command = Request::default()
		.argument(&["--impure"])
		.option("attribute", vec!["default", "checks.x86_64-linux.module"])
		.command("nix-build");

	assert!(
		command
			.argv
			.join(" ")
			.ends_with("--print-build-logs --impure .#default .#checks.x86_64-linux.module")
	);
}

#[test]
fn formatter_announces_the_path_in_1_argument_with_its_flag() {
	for (name, flag) in [
		("nixfmt", "--filename={file}"),
		("ruff-format", "--stdin-filename={root}/{file}"),
		("stylua", "--stdin-filepath={file}"),
		("taplo-format", "--stdin-filepath={file}"),
		("tombi-format", "--stdin-filename={file}"),
	] {
		assert!(
			Request::default()
				.format(name)
				.argv
				.contains(&flag.to_owned()),
			"{name}"
		);
	}
}

#[test]
fn no_tool_keeps_a_cache_or_reaches_the_network_on_commit() {
	for (name, flag) in [
		("deny", "--offline"),
		("ruff", "--no-cache"),
		("ruff-format", "--no-cache"),
		("tombi", "--no-cache"),
		("tombi", "--offline"),
		("tombi-format", "--no-cache"),
		("tombi-format", "--offline"),
	] {
		let kind = Request::default().build(name).unwrap();

		assert!(argv(kind).unwrap().contains(&flag.to_owned()), "{name}");
	}
}
