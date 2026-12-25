use std::collections::BTreeMap;
use std::env;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use once::KeyEncoder;

use crate::content_text::content_text;
use crate::home_config::HomeFolder;

const DOMAIN: &str = "nix configuration";
const OTHER_LIST: [&str; 3] = [
	"$XDG_CONFIG_HOME/nix/registry.json",
	"$XDG_CONFIG_HOME/nixpkgs/config.nix",
	".nixpkgs/config.nix",
];
const SYSTEM_LIST: [&str; 2] = ["/etc/nix/nix.conf", "/etc/nix/registry.json"];
const USER: &str = "$XDG_CONFIG_HOME/nix/nix.conf";
const USER_VARIABLE: &str = "NIX_USER_CONF_FILES";
const VERSION: u32 = 1;

pub(crate) fn nix_part(variable_map: &BTreeMap<OsString, OsString>) -> String {
	let home = HomeFolder::of(variable_map);
	let user_list: Vec<PathBuf> = variable_map.get(OsStr::new(USER_VARIABLE)).map_or_else(
		|| home.path(USER).into_iter().collect(),
		|value| env::split_paths(value).collect(),
	);
	let mut encoder = KeyEncoder::new(DOMAIN, VERSION);
	for path in SYSTEM_LIST
		.iter()
		.map(Path::new)
		.chain(user_list.iter().map(PathBuf::as_path))
	{
		encoder.push_text(&content_text(path));
	}
	for entry in OTHER_LIST {
		let text = home.path(entry).map(|path| content_text(&path));
		encoder.push_optional_text(text.as_deref());
	}
	encoder.key().to_string()
}
