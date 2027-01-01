use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use crate::Caller;
use crate::own_home::wanted_home;
use crate::variable_name::is_barred;

const DEFAULT_LIST: [(&str, &str); 2] = [("CARGO_HOME", ".cargo"), ("RUSTUP_HOME", ".rustup")];
const END_LIST: [&str; 6] = [
	"_CACHE",
	"_CACHE_DIR",
	"_DATA_DIR",
	"_HOME",
	"_INSTALL_DIR",
	"_ROOT",
];
const OTHER_START_LIST: [&str; 3] = ["DIRENV_", "XDG_", "__"];

fn default_list(caller: &Caller) -> impl Iterator<Item = (OsString, OsString)> {
	DEFAULT_LIST.into_iter().filter_map(|(name, below_home)| {
		let folder =
			given_folder(caller, name).or_else(|| Some(wanted_home(caller)?.join(below_home)))?;
		Some((name.into(), folder.into_os_string()))
	})
}

fn given_folder(caller: &Caller, name: &str) -> Option<PathBuf> {
	caller
		.variable(name)
		.filter(|folder| !folder.is_empty())
		.map(|folder| caller.directory.join(folder))
}

pub(crate) fn is_tool_folder_name(name: &OsStr) -> bool {
	let name_list = name.as_bytes();
	!is_barred(name)
		&& END_LIST
			.iter()
			.any(|end| name_list.ends_with(end.as_bytes()))
		&& !OTHER_START_LIST
			.iter()
			.any(|start| name_list.starts_with(start.as_bytes()))
}

pub(crate) fn tool_folder_map(caller: &Caller) -> BTreeMap<OsString, OsString> {
	default_list(caller).chain(named_list(caller)).collect()
}

pub(crate) fn named_list(caller: &Caller) -> impl Iterator<Item = (OsString, OsString)> {
	caller
		.variable_map
		.iter()
		.filter(|(name, value)| is_tool_folder_name(name) && !value.is_empty())
		.map(|(name, value)| (name, caller.directory.join(Path::new(value))))
		.filter(|(_, folder)| folder.is_dir())
		.map(|(name, folder)| (name.clone(), folder.into_os_string()))
}
