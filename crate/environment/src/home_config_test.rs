use std::ffi::OsStr;
use std::fs;

use setting::{Check, Kind, ToolCommand};

use crate::test_support::{Sandbox, of_kind, preset_command};

const CONFIG_ENTRY: &str = "home $XDG_CONFIG_HOME/tool.toml";
const HOME_ENTRY: &str = "home .tool.toml";

fn with_home_config() -> Check {
	Check {
		preset: Some("sample".to_owned()),
		..of_kind(Kind::Command(ToolCommand {
			argv: vec!["tool".to_owned()],
			home_config_list: vec![
				"$XDG_CONFIG_HOME/tool.toml".to_owned(),
				".tool.toml".to_owned(),
			],
			..ToolCommand::default()
		}))
	}
}

fn part(sandbox: &Sandbox, check: &Check, name: &str) -> Option<String> {
	sandbox.environment(check).part_map.get(name).cloned()
}

#[test]
fn private_home_has_no_configuration() {
	let mut sandbox = Sandbox::new();
	sandbox.unset("HOME");
	let part_map = sandbox.environment(&with_home_config()).part_map;
	assert!(!part_map.keys().any(|name| name.starts_with("home ")));
}

#[test]
fn home_of_the_caller_is_given_to_every_check() {
	let mut sandbox = Sandbox::new();
	sandbox.set("XDG_CACHE_HOME", "/cache");
	let mut network = with_home_config();
	network.network = true;
	let mut asking = with_home_config();
	asking.pass_env_list = vec!["HOME".to_owned()];
	for check in [
		network,
		asking,
		preset_command(&["nix"]),
		preset_command(&["tool"]),
	] {
		let variable_map = sandbox.variable_map(&check);
		assert_eq!(variable_map[OsStr::new("HOME")], sandbox.path("home"));
		assert_eq!(variable_map[OsStr::new("XDG_CACHE_HOME")], "/cache");
		assert!(!variable_map.contains_key(OsStr::new("GIT_CONFIG_GLOBAL")));
		assert!(!variable_map.contains_key(OsStr::new("GIT_CONFIG_NOSYSTEM")));
	}
}

#[test]
fn own_home_entry_wins_over_the_one_of_the_caller() {
	let mut sandbox = Sandbox::new();
	let mut check = with_home_config();
	check.network = true;
	check.pass_env_list = vec!["HOME".to_owned()];
	drop(
		check
			.env_map
			.insert("HOME".to_owned(), "{root}/home".to_owned()),
	);
	sandbox.set("XDG_CACHE_HOME", "/cache");
	let variable_map = sandbox.variable_map(&check);
	assert_eq!(
		variable_map[OsStr::new("HOME")],
		sandbox.path("work/one/home")
	);
	assert_eq!(variable_map[OsStr::new("GIT_CONFIG_GLOBAL")], "/dev/null");
	assert!(!variable_map.contains_key(OsStr::new("XDG_CACHE_HOME")));
	let absent = part(&sandbox, &check, HOME_ENTRY).unwrap();
	drop(sandbox.write("work/one/home/.tool.toml", "a"));
	assert_ne!(part(&sandbox, &check, HOME_ENTRY).unwrap(), absent);
}

#[test]
fn configuration_of_the_home_is_keyed_by_content() {
	let mut sandbox = Sandbox::new();
	let mut check = with_home_config();
	check.network = true;
	assert_eq!(part(&sandbox, &check, HOME_ENTRY).unwrap(), "absent");
	drop(sandbox.write("home/.config/tool.toml", "a"));
	let default_place = part(&sandbox, &check, CONFIG_ENTRY).unwrap();
	assert_ne!(default_place, "absent");
	assert_eq!(part(&sandbox, &check, HOME_ENTRY).unwrap(), "absent");
	sandbox.set("XDG_CONFIG_HOME", sandbox.path("config"));
	assert_eq!(part(&sandbox, &check, CONFIG_ENTRY).unwrap(), "absent");
	drop(sandbox.write("config/tool.toml", "a"));
	assert_eq!(part(&sandbox, &check, CONFIG_ENTRY).unwrap(), default_place);
}

#[test]
fn passed_config_folder_is_keyed_even_with_a_private_home() {
	let mut sandbox = Sandbox::new();
	sandbox.set("XDG_CONFIG_HOME", sandbox.path("config"));
	let mut check = with_home_config();
	check.pass_env_list = vec!["XDG_CONFIG_HOME".to_owned()];
	let absent = part(&sandbox, &check, CONFIG_ENTRY).unwrap();
	drop(sandbox.write("config/tool.toml", "a"));
	assert_ne!(part(&sandbox, &check, CONFIG_ENTRY).unwrap(), absent);
}

#[test]
fn git_configuration_counts_where_the_home_is_used() {
	let sandbox = Sandbox::new();
	let mut check = with_home_config();
	assert_eq!(part(&sandbox, &check, "home .gitconfig"), None);
	check.network = true;
	for (file, name) in [
		("home/.gitconfig", "home .gitconfig"),
		(
			"home/.config/git/config",
			"home $XDG_CONFIG_HOME/git/config",
		),
	] {
		let absent = part(&sandbox, &check, name).unwrap();
		drop(sandbox.write(file, "[user]"));
		assert_ne!(part(&sandbox, &check, name).unwrap(), absent);
	}
}

#[test]
fn cargo_configuration_is_keyed_for_cargo_and_own_commands() {
	let sandbox = Sandbox::new();
	let name = "cargo home config.toml";
	let lint = preset_command(&["cargo"]);
	let own = Check {
		preset: None,
		..preset_command(&["make"])
	};
	assert_eq!(part(&sandbox, &preset_command(&["typos"]), name), None);
	for check in [&lint, &own] {
		let before = part(&sandbox, check, name).unwrap();
		drop(sandbox.write("home/.cargo/config.toml", "[build]"));
		let with_file = part(&sandbox, check, name).unwrap();
		assert_ne!(with_file, before);
		drop(sandbox.write("home/.cargo/config", "[build]"));
		assert_ne!(part(&sandbox, check, name).unwrap(), with_file);
		fs::remove_dir_all(sandbox.path("home/.cargo")).unwrap();
	}
}

#[test]
fn nix_configuration_is_keyed_by_content() {
	let mut sandbox = Sandbox::new();
	let check = preset_command(&["nix"]);
	let name = "nix config";
	assert_eq!(part(&sandbox, &preset_command(&["nixfmt"]), name), None);
	let mut seen_list = vec![part(&sandbox, &check, name).unwrap()];
	for file in [
		"home/.config/nix/nix.conf",
		"home/.config/nix/registry.json",
		"home/.config/nixpkgs/config.nix",
	] {
		drop(sandbox.write(file, "{ }"));
		let now = part(&sandbox, &check, name).unwrap();
		assert!(!seen_list.contains(&now), "{file}");
		seen_list.push(now);
	}
	let own = sandbox.write("own.conf", "cores = 1");
	sandbox.set("NIX_USER_CONF_FILES", &own);
	let one = part(&sandbox, &check, name).unwrap();
	drop(sandbox.write("own.conf", "cores = 2"));
	assert_ne!(part(&sandbox, &check, name).unwrap(), one);
}

#[test]
fn configuration_of_a_known_tool_counts_for_every_own_command() {
	let sandbox = Sandbox::new();
	let own = Check {
		preset: None,
		..preset_command(&["make", "lint"])
	};
	let name = "home $XDG_CONFIG_HOME/ruff/ruff.toml";
	assert_eq!(part(&sandbox, &own, name), None);
	drop(sandbox.write("home/.config/ruff/ruff.toml", "a"));
	let one = part(&sandbox, &own, name).unwrap();
	drop(sandbox.write("home/.config/ruff/ruff.toml", "b"));
	assert_ne!(part(&sandbox, &own, name).unwrap(), one);
	assert_eq!(part(&sandbox, &preset_command(&["typos"]), name), None);
}

#[test]
fn git_configuration_the_caller_names_is_in_force_and_counts() {
	let mut sandbox = Sandbox::new();
	let own = Check {
		preset: None,
		..preset_command(&["make"])
	};
	let file = sandbox.write("own.gitconfig", "a");
	sandbox.set("GIT_CONFIG_GLOBAL", &file);
	assert_eq!(
		sandbox.variable_map(&own)[OsStr::new("GIT_CONFIG_GLOBAL")],
		file
	);
	let one = part(&sandbox, &own, "home GIT_CONFIG_GLOBAL").unwrap();
	drop(sandbox.write("own.gitconfig", "b"));
	assert_ne!(part(&sandbox, &own, "home GIT_CONFIG_GLOBAL").unwrap(), one);
}

#[test]
fn system_configuration_of_git_counts() {
	let mut sandbox = Sandbox::new();
	let own = Check {
		preset: None,
		..preset_command(&["make"])
	};
	let name = "git system config";
	assert!(part(&sandbox, &own, name).is_some());
	let file = sandbox.write("system.gitconfig", "a");
	sandbox.set("GIT_CONFIG_SYSTEM", &file);
	let one = part(&sandbox, &own, name).unwrap();
	drop(sandbox.write("system.gitconfig", "b"));
	assert_ne!(part(&sandbox, &own, name).unwrap(), one);
	sandbox.set("GIT_CONFIG_NOSYSTEM", "false");
	assert!(part(&sandbox, &own, name).is_some());
	sandbox.set("GIT_CONFIG_NOSYSTEM", "1");
	assert_eq!(part(&sandbox, &own, name), None);
}

#[test]
fn switched_version_of_a_version_manager_counts() {
	let mut sandbox = Sandbox::new();
	let own = Check {
		preset: None,
		..preset_command(&["make"])
	};
	sandbox.set("PYENV_ROOT", sandbox.path("pyenv"));
	for (name, file) in [
		("home $PYENV_ROOT/version", "pyenv/version"),
		("home .pyenv/version", "home/.pyenv/version"),
		("home .tool-versions", "home/.tool-versions"),
		(
			"home $XDG_CONFIG_HOME/mise/config.toml",
			"home/.config/mise/config.toml",
		),
	] {
		drop(sandbox.write(file, "a"));
		let one = part(&sandbox, &own, name).unwrap();
		drop(sandbox.write(file, "b"));
		assert_ne!(part(&sandbox, &own, name).unwrap(), one, "{name}");
	}
}
