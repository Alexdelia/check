use std::path::Path;

use crate::preset::test_support::{Request, found};
use crate::{Kind, preset_list};

#[test]
fn lookup_outside_of_the_project_is_named() {
	for preset in preset_list() {
		let home_config_list = match Request::default().with_required(preset).build(preset.name) {
			Ok(Kind::Command(command)) => command.home_config_list,
			Ok(Kind::Format(format)) => format.home_config_list,
			_ => Vec::new(),
		};
		for name in home_config_list {
			let relative = name.strip_prefix("$XDG_CONFIG_HOME/").unwrap_or(&name);

			assert!(!relative.contains('$') && Path::new(relative).is_relative());
		}
	}
	assert!(found("clippy").env.contains(&"RUSTFLAGS"));
	assert!(!found("clippy").env.contains(&"CARGO_*"));
}
