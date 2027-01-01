use crate::preset::cargo::cargo_command;
use crate::preset::license_file::license_path_list;
use crate::preset::preset_tool::PresetTool;
use crate::preset::tool_argv::owned;
use crate::preset::tool_template::ToolTemplate;
use crate::{Kind, PresetInput, ToolCommand};

const DENY_JUDGED: &str = "check";
const DENY_PROGRAM: &str = "cargo-deny";
const OUTDATED_PROGRAM: &str = "cargo-outdated";

pub(super) fn dependency(tool: &PresetTool, input: &PresetInput<'_>) -> Kind {
	let command = cargo_command(tool, input);
	Kind::Command(match tool.command.first().map(String::as_str) {
		Some(DENY_PROGRAM) => ToolCommand {
			argv: deny_argv(tool, input),
			config_path_list: license_path_list(input),
			..command
		},
		Some(OUTDATED_PROGRAM) => ToolCommand {
			rewritten_name_list: owned(&["Cargo.lock"]),
			..command
		},
		_ => command,
	})
}

fn deny_argv(tool: &PresetTool, input: &PresetInput<'_>) -> Vec<String> {
	let place = tool
		.command
		.iter()
		.position(|word| word == DENY_JUDGED)
		.unwrap_or(tool.command.len());
	let (before, judged) = tool
		.command
		.split_at_checked(place)
		.unwrap_or((&tool.command, &[]));
	ToolTemplate::new(tool).argv(input, before, judged)
}
