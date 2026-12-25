use crate::preset::cargo::{CARGO_CONFIG, cargo_command};
use crate::preset::option_value::text_list;
use crate::preset::outside_package::outside_list;
use crate::preset::tool_argv::{ToolArgv, owned};
use crate::{Kind, PresetInput, ToolCommand, VARIANT_PLACEHOLDER};

const CONFIG: &[&str] = &[".clippy.toml", "clippy.toml"];
const EVERY_TARGET: &str = "--all-targets";
const TARGET_FLAG_LIST: [&str; 10] = [
	EVERY_TARGET,
	"--bench",
	"--benches",
	"--bin",
	"--bins",
	"--example",
	"--examples",
	"--lib",
	"--test",
	"--tests",
];
const WORKSPACE: &[&str] = &["--workspace"];

pub(super) fn clippy(input: &PresetInput<'_>) -> Result<Kind, String> {
	let lint_list = text_list(input, "lint")?.unwrap_or_default();
	let argv = |mode: &[&str], target: &[&str], level: &[&str]| {
		let mut argv = ToolArgv::new(input, &["cargo", "clippy", "--locked"])
			.with(mode)
			.argument(WORKSPACE)
			.with(target)
			.with(&["--"])
			.with(level)
			.done();
		argv.extend(lint_list.iter().cloned());
		argv
	};
	let target: &[&str] = if chooses_target(input) {
		&[]
	} else {
		&[EVERY_TARGET]
	};
	Ok(Kind::Command(ToolCommand {
		compiles: true,
		config_name_list: owned(&[CARGO_CONFIG, CONFIG].concat()),
		fix: Some(argv(
			&["--fix", "--allow-dirty", "--allow-staged", "--allow-no-vcs"],
			target,
			&["--deny", "warnings"],
		)),
		outside_list: outside_list(input),
		variant_list: if target.is_empty() {
			Vec::new()
		} else {
			vec![Vec::new(), owned(target)]
		},
		..cargo_command(
			argv(
				&["--message-format=json"],
				&[VARIANT_PLACEHOLDER],
				&["--cap-lints", "warn"],
			),
			&["cargo-clippy", "clippy-driver", "rustc"],
		)
	}))
}

fn chooses_target(input: &PresetInput<'_>) -> bool {
	input.argument.is_some_and(|argument| {
		argument.iter().any(|text| {
			let flag = text.split('=').next().unwrap_or(text);
			TARGET_FLAG_LIST.contains(&flag)
		})
	})
}
