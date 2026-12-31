use std::ffi::OsStr;
use std::path::Path;
use std::sync::Arc;

use crate::preset::edition::{RUSTFMT_CONFIG, default_edition, given_edition};
use crate::preset::edition_group::{EditionMap, edition_map, group_map, own_group_map};
use crate::preset::nearest_config::NearestConfig;
use crate::preset::outline::{files, per_file};
use crate::preset::tool_argv::{ToolArgv, config_path_list, owned};
use crate::{ArgvGroup, Kind, Preset, PresetFile, PresetInput, PresetReach, ToolFormat};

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
const RUST: PresetFile = files(&["*.rs"]);
const STDIN: &[&str] = &["rustfmt", "--emit", "stdout", "--color", "never"];

pub(super) const PRESET_LIST: &[Preset] = &[Preset {
	detect: RUST.include,
	env: &["RUSTUP_TOOLCHAIN"],
	file: RUST,
	option: &["edition"],
	program: Some("rustfmt"),
	reach,
	..per_file("rustfmt", "Rust format", rustfmt)
}];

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

fn reach(input: &PresetInput<'_>) -> PresetReach {
	PresetReach {
		path_set: input
			.project
			.formatted_source(input.directory)
			.map(|formatted| Arc::new(formatted.keys().cloned().collect())),
		..PresetReach::default()
	}
}

fn rustfmt(input: &PresetInput<'_>) -> Result<Kind, String> {
	let argv = |mode: &[&str], edition: Option<String>| {
		ToolArgv::new(input, mode)
			.option("--edition", edition)
			.config("--config-path")
			.argument(&[])
			.done()
	};
	let is_asked = leaves_a_file_out(input);
	let asked = |edition: Option<String>| is_asked.then(|| argv(ASK, edition));
	let (default, own) = edition_choice(input)?;
	Ok(Kind::Format(ToolFormat {
		argv: argv(STDIN, default.clone()),
		argv_group_list: own
			.into_iter()
			.map(|(directory, edition)| ArgvGroup {
				argv: argv(STDIN, Some(edition.clone())),
				ask_argv: asked(Some(edition)),
				directory,
			})
			.collect(),
		ask_argv: asked(default.clone()),
		beside: true,
		config_name_list: owned(RUSTFMT_CONFIG),
		config_path_list: config_path_list(input),
		home_config_list: owned(&[
			"$XDG_CONFIG_HOME/rustfmt/.rustfmt.toml",
			"$XDG_CONFIG_HOME/rustfmt/rustfmt.toml",
			".rustfmt.toml",
			"rustfmt.toml",
		]),
		list_argv: Some(argv(LIST, default)),
		stdin: true,
		..ToolFormat::default()
	}))
}
