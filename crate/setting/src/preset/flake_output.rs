use crate::preset::option_value::{required, text_list};
use crate::preset::preset_tool::PresetTool;
use crate::preset::tool_template::ToolTemplate;
use crate::{Kind, PresetInput};

const ATTRIBUTE: &str = "attribute";

pub(super) fn flake_output(tool: &PresetTool, input: &PresetInput<'_>) -> Result<Kind, String> {
	let attribute_list = required(
		text_list(input, ATTRIBUTE)?,
		ATTRIBUTE,
		"a list of flake outputs such as [\"default\"]",
	)?;
	let mut command = ToolTemplate::new(tool).command(input);
	command.argv.extend(
		attribute_list
			.iter()
			.map(|attribute| format!(".#{attribute}")),
	);
	Ok(Kind::Command(command))
}
