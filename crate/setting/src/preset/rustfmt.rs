use crate::preset::edition::{RUSTFMT_CONFIG, default_edition, given_edition};
use crate::preset::edition_group::{EditionMap, edition_map, group_map};
use crate::preset::outline::{files, per_file};
use crate::preset::tool_argv::{ToolArgv, config_path_list, owned};
use crate::{ArgvGroup, Kind, Preset, PresetFile, PresetInput, ToolFormat};

const LIST: &[&str] = &["rustfmt", "--check", "-l", "--color", "never"];
const RUST: PresetFile = files(&["*.rs"]);
const STDIN: &[&str] = &["rustfmt", "--emit", "stdout", "--color", "never"];

pub(super) const PRESET_LIST: &[Preset] = &[Preset {
	detect: RUST.include,
	env: &["RUSTUP_TOOLCHAIN"],
	file: RUST,
	option: &["edition"],
	program: Some("rustfmt"),
	..per_file("rustfmt", "Rust format", rustfmt)
}];

fn edition_choice(input: &PresetInput<'_>) -> Result<(Option<String>, EditionMap), String> {
	if let Some(given) = given_edition(input)? {
		return Ok((Some(given), EditionMap::new()));
	}
	let known = edition_map(input);
	let default = default_edition(input, &known)?;
	let own = group_map(&known, default.as_deref());
	Ok((default, own))
}

fn rustfmt(input: &PresetInput<'_>) -> Result<Kind, String> {
	let argv = |mode: &[&str], edition: Option<String>| {
		ToolArgv::new(input, mode)
			.option("--edition", edition)
			.config("--config-path")
			.argument(&[])
			.done()
	};
	let (default, own) = edition_choice(input)?;
	Ok(Kind::Format(ToolFormat {
		argv: argv(STDIN, default.clone()),
		argv_group_list: own
			.into_iter()
			.map(|(directory, edition)| ArgvGroup {
				argv: argv(STDIN, Some(edition)),
				directory,
			})
			.collect(),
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
