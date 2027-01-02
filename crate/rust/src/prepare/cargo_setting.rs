use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};

use toml::{Table, Value};

const CACHE_NAME_LIST: [&str; 3] = ["cachepot", "ccache", "sccache"];
const FILE_LIST: [&str; 2] = ["config", "config.toml"];
const FOLDER: &str = ".cargo";
const HOME: &str = "HOME";
const HOME_FOLDER: &str = "CARGO_HOME";
const TARGET_VARIABLE: &str = "CARGO_BUILD_TARGET";
const WRAPPER_VARIABLE_LIST: [&str; 2] = ["RUSTC_WRAPPER", "CARGO_BUILD_RUSTC_WRAPPER"];

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct CargoSetting {
	pub target_list: Vec<String>,
	pub wrapper: Option<OsString>,
}

impl CargoSetting {
	#[must_use]
	pub fn compiles_in_a_cache(&self) -> bool {
		self.wrapper
			.as_ref()
			.and_then(|wrapper| Path::new(wrapper).file_stem())
			.is_some_and(|name| CACHE_NAME_LIST.iter().any(|known| name == *known))
	}

	#[must_use]
	pub fn read(directory: &Path, env_list: &[(OsString, OsString)]) -> Self {
		let build_list: Vec<Table> = file_list(directory, env_list)
			.iter()
			.filter_map(|path| fs::read_to_string(path).ok()?.parse::<Table>().ok())
			.filter_map(|table| table.get("build")?.as_table().cloned())
			.collect();
		let nearest = |key: &str| build_list.iter().find_map(|build| build.get(key));
		Self {
			target_list: variable(env_list, TARGET_VARIABLE).map_or_else(
				|| nearest("target").map_or_default(text_list),
				|target| vec![target.to_string_lossy().into_owned()],
			),
			wrapper: WRAPPER_VARIABLE_LIST
				.iter()
				.find_map(|name| variable(env_list, name))
				.map(OsStr::to_owned)
				.or_else(|| Some(nearest("rustc-wrapper")?.as_str()?.into())),
		}
	}
}

fn file_list(directory: &Path, env_list: &[(OsString, OsString)]) -> Vec<PathBuf> {
	let home = variable(env_list, HOME_FOLDER)
		.map(PathBuf::from)
		.or_else(|| Some(Path::new(variable(env_list, HOME)?).join(FOLDER)));
	directory
		.ancestors()
		.map(|folder| folder.join(FOLDER))
		.chain(home)
		.flat_map(|folder| FILE_LIST.map(|name| folder.join(name)))
		.collect()
}

fn text_list(value: &Value) -> Vec<String> {
	value.as_array().map_or_else(
		|| value.as_str().map(str::to_owned).into_iter().collect(),
		|list| {
			list.iter()
				.filter_map(Value::as_str)
				.map(str::to_owned)
				.collect()
		},
	)
}

fn variable<'env>(env_list: &'env [(OsString, OsString)], wanted: &str) -> Option<&'env OsStr> {
	env_list
		.iter()
		.rev()
		.find(|(name, _)| name == wanted)
		.map(|(_, value)| value.as_os_str())
}
