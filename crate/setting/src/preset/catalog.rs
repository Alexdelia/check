use std::sync::LazyLock;

use crate::Preset;
use crate::preset::{
	cargo, container, dependency, lua, nix, policy, python, rustfmt, shell, text, toml_file, web,
	workflow, yaml,
};

static PRESET_LIST: LazyLock<Vec<Preset>> = LazyLock::new(|| {
	[
		policy::PRESET_LIST,
		text::PRESET_LIST,
		shell::PRESET_LIST,
		nix::PRESET_LIST,
		rustfmt::PRESET_LIST,
		cargo::PRESET_LIST,
		dependency::PRESET_LIST,
		python::PRESET_LIST,
		web::PRESET_LIST,
		toml_file::PRESET_LIST,
		yaml::PRESET_LIST,
		lua::PRESET_LIST,
		container::PRESET_LIST,
		workflow::PRESET_LIST,
	]
	.concat()
});

#[must_use]
pub fn preset(name: &str) -> Option<&'static Preset> {
	preset_list().iter().find(|preset| preset.name == name)
}

#[must_use]
pub fn preset_list() -> &'static [Preset] {
	&PRESET_LIST
}
