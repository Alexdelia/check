use crate::preset::outline::{files, per_file};
use crate::preset::tool_argv::{ToolArgv, config_path_list, owned};
use crate::{Kind, Preset, PresetFile, PresetInput, ToolFormat};

const LUA: PresetFile = files(&["*.lua", "*.luau"]);

pub(super) const PRESET_LIST: &[Preset] = &[Preset {
	detect: LUA.include,
	file: LUA,
	program: Some("stylua"),
	..per_file("stylua", "Lua format", |input| {
		Ok(Kind::Format(stylua(input)))
	})
}];

fn stylua(input: &PresetInput<'_>) -> ToolFormat {
	ToolFormat {
		argv: ToolArgv::new(
			input,
			&[
				"stylua",
				"--color",
				"never",
				"--search-parent-directories",
				"--respect-ignores",
				"--stdin-filepath={file}",
			],
		)
		.config("--config-path")
		.argument(&[])
		.stdin_last(),
		config_name_list: owned(&[
			".editorconfig",
			".stylua.toml",
			".styluaignore",
			"stylua.toml",
		]),
		config_path_list: config_path_list(input),
		home_config_list: owned(&[
			"$XDG_CONFIG_HOME/.stylua.toml",
			"$XDG_CONFIG_HOME/stylua.toml",
			"$XDG_CONFIG_HOME/stylua/.stylua.toml",
			"$XDG_CONFIG_HOME/stylua/stylua.toml",
		]),
		stdin: true,
		..ToolFormat::default()
	}
}
