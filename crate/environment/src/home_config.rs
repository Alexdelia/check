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
const DOMAIN: &str = "cargo home";
const PLACEHOLDER_START: char = '$';
const VERSION: u32 = 1;

#[derive(Clone, Copy)]
pub(crate) struct HomeFolder<'map> {
	variable_map: &'map BTreeMap<OsString, OsString>,
}

impl<'map> HomeFolder<'map> {
	fn named(self, name: &str) -> Option<&'map Path> {
		folder(self.variable_map, name)
	}

	pub(crate) const fn of(variable_map: &'map BTreeMap<OsString, OsString>) -> Self {
		Self { variable_map }
	}

	pub(crate) fn path(self, entry: &str) -> Option<PathBuf> {
		let Some((name, below)) = entry
			.strip_prefix(PLACEHOLDER_START)
			.and_then(|named| named.split_once('/'))
		else {
			return Some(self.named(HOME)?.join(entry));
		};
		self.named(name)
			.map(Path::to_path_buf)
			.or_else(|| {
				let home = self.named(HOME).filter(|_| name == CONFIG_HOME)?;
				Some(home.join(CONFIG_BELOW_HOME))
			})
			.map(|folder| folder.join(below))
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
