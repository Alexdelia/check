use std::ffi::OsStr;
use std::path::Path;
use std::sync::Arc;

use crate::preset::edition::{RUSTFMT_CONFIG, default_edition, given_edition};
use crate::preset::edition_group::{EditionMap, edition_map, group_map, own_group_map};
use crate::preset::nearest_config::NearestConfig;
use crate::preset::preset_tool::PresetTool;
use crate::preset::tool_argv::{ToolArgv, owned};
use crate::preset::tool_template::ToolTemplate;
use crate::{ArgvGroup, Kind, PresetInput, PresetReach, ToolFormat};

const ASK: &[&str] = &[
	"rustfmt",
	"--check",
	"-l",
	"--color",
	"never",
	"--config",
	"skip_children=true",
];
const LEAVING_KEY_LIST: &[&str] = &["format_generated_files", "ignore"];
const LIST: &[&str] = &["rustfmt", "--check", "-l", "--color", "never"];

fn edition_choice(input: &PresetInput<'_>) -> Result<(Option<String>, EditionMap), String> {
	if let Some(given) = given_edition(input)? {
		return Ok((Some(given), EditionMap::new()));
	}
	let known = edition_map(input);
	let default = default_edition(input, &known)?;
	let mut own = group_map(&known, default.as_deref());
	if let Some(formatted) = input.project.formatted_source(input.directory) {
		own.extend(own_group_map(&formatted, &own, default.as_deref()));
	}
	Ok((default, own))
}

fn leaves_a_file_out(input: &PresetInput<'_>) -> bool {
	let names_it = |text: &str| LEAVING_KEY_LIST.iter().any(|key| text.contains(key));
	let is_config = |path: &Path| {
		path.file_name()
			.and_then(OsStr::to_str)
			.is_some_and(|name| RUSTFMT_CONFIG.contains(&name))
	};
	NearestConfig::used(input, RUSTFMT_CONFIG).is_some_and(|config| names_it(&config.text))
		|| (input.config.is_none()
			&& input
				.project
				.text_list(is_config)
				.iter()
				.any(|(_, text)| names_it(text)))
}

pub(super) fn reach(input: &PresetInput<'_>) -> PresetReach {
	PresetReach {
		path_set: input
			.project
			.formatted_source(input.directory)
			.map(|formatted| Arc::new(formatted.keys().cloned().collect())),
		..PresetReach::default()
	}
}

pub(super) fn rustfmt(tool: &PresetTool, input: &PresetInput<'_>) -> Result<Kind, String> {
	let argv = |mode: &[String], edition: Option<String>| {
		let before = ToolArgv::new(input, mode)
			.option(Some("--edition"), edition)
			.done();
		ToolTemplate::new(tool).argv(input, &before, &[])
	};
	let is_asked = leaves_a_file_out(input);
	let asked = |edition: Option<String>| is_asked.then(|| argv(&owned(ASK), edition));
	let (default, own) = edition_choice(input)?;
	Ok(Kind::Format(ToolFormat {
		argv: argv(&tool.command, default.clone()),
		argv_group_list: own
			.into_iter()
			.map(|(directory, edition)| ArgvGroup {
				argv: argv(&tool.command, Some(edition.clone())),
				ask_argv: asked(Some(edition)),
				directory,
			})
			.collect(),
		ask_argv: asked(default.clone()),
		beside: true,
		list_argv: Some(argv(&owned(LIST), default)),
		stdin: true,
		..ToolTemplate::new(tool).format(input)
	}))
}
