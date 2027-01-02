use std::collections::BTreeMap;
use std::fs;
use std::io::{self, ErrorKind};
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use crate::Git;

const HEAD: &str = "HEAD";
const OWN_FILE: &str = "logs/HEAD";
const OWN_FOLDER_LIST: [&str; 3] = ["rebase-apply", "rebase-merge", "sequencer"];
const SHARED_FILE_LIST: [&str; 5] = [
	"info/attributes",
	"info/exclude",
	"info/grafts",
	"logs/refs/stash",
	"shallow",
];
const WORD_LINK: u8 = b'_';

type FileMap = BTreeMap<PathBuf, Vec<u8>>;

fn add_file(file_map: &mut FileMap, folder: &Path, name: &Path) -> io::Result<()> {
	let path = folder.join(name);
	let content = fs::metadata(&path).and_then(|metadata| {
		if metadata.is_file() {
			fs::read(&path).map(Some)
		} else {
			Ok(None)
		}
	});
	match content {
		Err(error) if matches!(error.kind(), ErrorKind::NotADirectory | ErrorKind::NotFound) => {}
		Err(error) => return Err(error),
		Ok(found) => file_map.extend(found.map(|text| (name.to_path_buf(), text))),
	}
	Ok(())
}

fn add_folder(file_map: &mut FileMap, folder: &Path, name: &Path) -> io::Result<()> {
	for child in name_list(&folder.join(name))? {
		let path = name.join(child);
		if folder.join(&path).is_dir() {
			add_folder(file_map, folder, &path)?;
		} else {
			add_file(file_map, folder, &path)?;
		}
	}
	Ok(())
}

fn is_state_of_the_worktree(name: &Path) -> bool {
	name != Path::new(HEAD)
		&& name
			.as_os_str()
			.as_bytes()
			.iter()
			.all(|byte| byte.is_ascii_uppercase() || *byte == WORD_LINK)
}

fn name_list(folder: &Path) -> io::Result<Vec<PathBuf>> {
	match fs::read_dir(folder) {
		Err(error) if matches!(error.kind(), ErrorKind::NotADirectory | ErrorKind::NotFound) => {
			Ok(Vec::new())
		}
		Err(error) => Err(error),
		Ok(found) => found
			.map(|entry| entry.map(|known| PathBuf::from(known.file_name())))
			.collect(),
	}
}

pub(crate) fn state_map(git: &Git<'_>, is_own_head: bool) -> io::Result<FileMap> {
	let mut file_map = FileMap::new();
	for name in SHARED_FILE_LIST {
		add_file(&mut file_map, git.common_dir(), Path::new(name))?;
	}
	if !is_own_head {
		return Ok(file_map);
	}
	let own = git.git_dir();
	add_file(&mut file_map, own, Path::new(OWN_FILE))?;
	for name in name_list(own)? {
		if is_state_of_the_worktree(&name) {
			add_file(&mut file_map, own, &name)?;
		}
	}
	for name in OWN_FOLDER_LIST {
		add_folder(&mut file_map, own, Path::new(name))?;
	}
	Ok(file_map)
}
