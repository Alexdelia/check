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

#[derive(Clone, Copy)]
pub(crate) struct HomeFolder<'map> {
	config: Option<&'map Path>,
	home: Option<&'map Path>,
}

impl<'map> HomeFolder<'map> {
	pub(crate) fn of(variable_map: &'map BTreeMap<OsString, OsString>) -> Self {
		Self {
			config: folder(variable_map, CONFIG_HOME),
			home: folder(variable_map, HOME),
		}
	}

	pub(crate) fn path(self, entry: &str) -> Option<PathBuf> {
		let below_home = |below: &str| self.home.map(|folder| folder.join(below));
		Path::new(entry)
			.strip_prefix(CONFIG_PLACEHOLDER)
			.map_or_else(
				|_| below_home(entry),
				|below| {
					self.config
						.map(Path::to_path_buf)
						.or_else(|| below_home(CONFIG_BELOW_HOME))
						.map(|folder| folder.join(below))
				},
			)
	}
}

pub(crate) fn cargo_part(variable_map: &BTreeMap<OsString, OsString>) -> String {
	let cargo_home = folder(variable_map, CARGO_HOME);
	let mut encoder = KeyEncoder::new(DOMAIN, VERSION);
	for name in CARGO_CONFIG_LIST {
		let text = cargo_home.map(|folder| content_text(&folder.join(name)));
		encoder.push_optional_text(text.as_deref());
	}
	encoder.key().to_string()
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

pub(crate) fn home_part_map<'entry>(
	entry_list: impl Iterator<Item = &'entry str>,
	variable_map: &BTreeMap<OsString, OsString>,
) -> BTreeMap<String, String> {
	let home = HomeFolder::of(variable_map);
	entry_list
		.filter_map(|entry| {
			let path = home.path(entry)?;
			Some((format!("home {entry}"), content_text(&path)))
		})
		.collect()
}
