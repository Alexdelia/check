use crate::preset::edition::{RUSTFMT_CONFIG, edition};
use crate::preset::outline::{files, per_file};
use crate::preset::tool_argv::{ToolArgv, config_path_list, owned};
use crate::{Kind, Preset, PresetFile, PresetInput, ToolFormat};

const RUST: PresetFile = files(&["*.rs"]);

pub(super) const PRESET_LIST: &[Preset] = &[Preset {
	detect: RUST.include,
	env: &["RUSTUP_TOOLCHAIN"],
	file: RUST,
	option: &["edition"],
	program: Some("rustfmt"),
	..per_file("rustfmt", "Rust format", rustfmt)
}];

fn rustfmt(input: &PresetInput<'_>) -> Result<Kind, String> {
	Ok(Kind::Format(ToolFormat {
		argv: ToolArgv::new(input, &["rustfmt", "--emit", "stdout", "--color", "never"])
			.option("--edition", edition(input)?)
			.config("--config-path")
			.argument(&[])
			.done(),
		config_name_list: owned(RUSTFMT_CONFIG),
		config_path_list: config_path_list(input),
		home_config_list: owned(&[
			"$XDG_CONFIG_HOME/rustfmt/.rustfmt.toml",
			"$XDG_CONFIG_HOME/rustfmt/rustfmt.toml",
			".rustfmt.toml",
			"rustfmt.toml",
		]),
		stdin: true,
		..ToolFormat::default()
	}))
}
