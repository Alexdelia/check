use std::collections::BTreeSet;
use std::ffi::{OsStr, OsString};
use std::io;
use std::path::{Path, PathBuf};

use capture::Call;

use crate::folder_copy::entry_list;
use crate::target_argument::target_argument_list;
use crate::unit_folder::BUILD_FOLDER;

const DEBUG_FOLDER: &str = "debug";
const DEBUG_PROFILE: &str = "dev";
const OLD_UNIT_FOLDER: &str = "deps";

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ProfileFolder {
	pub path: PathBuf,
	pub profile: OsString,
	pub triple: Option<OsString>,
}

impl ProfileFolder {
	pub(crate) fn clean_argument_list(
		&self,
		target_dir: &Path,
		member_list: &[String],
	) -> Vec<OsString> {
		let member_set: BTreeSet<&String> = member_list.iter().collect();
		["clean", "--locked"]
			.map(OsString::from)
			.into_iter()
			.chain(target_argument_list(target_dir))
			.chain(["--profile".into(), self.profile.clone()])
			.chain(
				self.triple
					.iter()
					.flat_map(|triple| ["--target".into(), triple.clone()]),
			)
			.chain(
				member_set
					.into_iter()
					.flat_map(|member| ["--package".into(), member.into()]),
			)
			.collect()
	}

	fn open(path: &Path, triple: Option<&OsStr>) -> Option<Self> {
		let holds_unit = [BUILD_FOLDER, OLD_UNIT_FOLDER]
			.iter()
			.any(|name| path.join(name).is_dir());
		let name = path.file_name().filter(|_| holds_unit)?;
		Some(Self {
			path: path.to_path_buf(),
			profile: if name == DEBUG_FOLDER {
				DEBUG_PROFILE.into()
			} else {
				name.to_owned()
			},
			triple: triple.map(OsStr::to_owned),
		})
	}
}

pub fn clean_call_list(
	root: &Path,
	target_dir: &Path,
	member_list: &[String],
) -> io::Result<Vec<Call>> {
	if member_list.is_empty() {
		return Ok(Vec::new());
	}
	Ok(profile_folder_list(target_dir)?
		.iter()
		.map(|folder| {
			Call::new("cargo", root)
				.argument_list(folder.clean_argument_list(target_dir, member_list))
		})
		.collect())
}

pub(crate) fn profile_folder_list(target_dir: &Path) -> io::Result<Vec<ProfileFolder>> {
	let mut folder_list = Vec::new();
	if !target_dir.is_dir() {
		return Ok(folder_list);
	}
	for path in entry_list(target_dir)? {
		if !path.is_dir() {
			continue;
		}
		if let Some(folder) = ProfileFolder::open(&path, None) {
			folder_list.push(folder);
			continue;
		}
		folder_list.extend(
			entry_list(&path)?
				.iter()
				.filter_map(|inner| ProfileFolder::open(inner, path.file_name())),
		);
	}
	Ok(folder_list)
}
