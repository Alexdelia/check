use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use once::KeyEncoder;

use crate::content_text::content_text;
use crate::variable_name::HOME;

const CARGO_CONFIG_LIST: [&str; 2] = ["config", "config.toml"];
const CARGO_HOME: &str = "CARGO_HOME";
const CONFIG_BELOW_HOME: &str = ".config";
const CONFIG_HOME: &str = "XDG_CONFIG_HOME";
const CONFIG_PLACEHOLDER: &str = "$XDG_CONFIG_HOME";
const DOMAIN: &str = "cargo home";
const VERSION: u32 = 1;

pub(crate) fn cargo_part(variable_map: &BTreeMap<OsString, OsString>) -> String {
	let folder = folder(variable_map, CARGO_HOME);
	let mut encoder = KeyEncoder::new(DOMAIN, VERSION);
	for name in CARGO_CONFIG_LIST {
		let text = folder.map(|home| content_text(&home.join(name)));
		encoder.push_optional_text(text.as_deref());
	}
	encoder.key().to_string()
}

fn config_path(entry: &str, home: Option<&Path>, config_home: Option<&Path>) -> Option<PathBuf> {
	Path::new(entry).strip_prefix(CONFIG_PLACEHOLDER).map_or_else(
		|_| home.map(|folder| folder.join(entry)),
		|below| {
			config_home
				.map(Path::to_path_buf)
				.or_else(|| home.map(|folder| folder.join(CONFIG_BELOW_HOME)))
				.map(|folder| folder.join(below))
		},
	)
}

fn folder<'map>(
	variable_map: &'map BTreeMap<OsString, OsString>,
	name: &str,
) -> Option<&'map Path> {
	variable_map
		.get(OsStr::new(name))
		.map(Path::new)
		.filter(|path| path.is_absolute())
}

pub(crate) fn home_part_map(
	entry_list: &[String],
	variable_map: &BTreeMap<OsString, OsString>,
) -> BTreeMap<String, String> {
	let home = folder(variable_map, HOME);
	let config_home = folder(variable_map, CONFIG_HOME);
	entry_list
		.iter()
		.filter_map(|entry| {
			let path = config_path(entry, home, config_home)?;
			Some((format!("home {entry}"), content_text(&path)))
		})
		.collect()
}
