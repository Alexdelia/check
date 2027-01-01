use crate::preset::cargo::cargo_command;
use crate::preset::option_value::text_list;
use crate::preset::preset_tool::PresetTool;
use crate::preset::tool_argv::{OPTION_END, owned};
use crate::preset::tool_template::ToolTemplate;
use crate::{Kind, PresetInput, ToolCommand, VARIANT_PLACEHOLDER};

const EVERY_TARGET: &str = "--all-targets";
const FIX: &[&str] = &["--fix", "--allow-dirty", "--allow-staged", "--allow-no-vcs"];
const FIX_LEVEL: &[&str] = &["--deny", "warnings"];
const LEVEL: &[&str] = &["--cap-lints", "warn"];
const REPORT: &[&str] = &["--message-format=json"];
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

pub(super) fn clippy(tool: &PresetTool, input: &PresetInput<'_>) -> Result<Kind, String> {
	let lint_list = text_list(input, "lint")?.unwrap_or_default();
	let argv = |mode: &[&str], target: &[&str], level: &[&str]| {
		let before = [tool.command.clone(), owned(mode)].concat();
		let end = [
			owned(target),
			owned(&[OPTION_END]),
			owned(level),
			lint_list.clone(),
		]
		.concat();
		ToolTemplate::new(tool).argv(input, &before, &end)
	};
	let target: &[&str] = if chooses_target(input) {
		&[]
	} else {
		&[EVERY_TARGET]
	};
	Ok(Kind::Command(ToolCommand {
		argv: argv(REPORT, &[VARIANT_PLACEHOLDER], LEVEL),
		compiles: true,
		fix: Some(argv(FIX, target, FIX_LEVEL)),
		variant_list: if target.is_empty() {
			Vec::new()
		} else {
			vec![Vec::new(), owned(target)]
		},
		..cargo_command(tool, input)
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
