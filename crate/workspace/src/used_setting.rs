use std::ffi::OsString;
use std::fs;
use std::io;
use std::os::unix::ffi::{OsStrExt as _, OsStringExt as _};
use std::path::{Path, PathBuf};

use setting::FILE_NAME;

use crate::{OpenRequest, ProjectPlace, RepositoryFolder, SettingFile, SettingOrigin};

const NAME: &str = "used";

pub(crate) fn keep_used_setting(
	repository: &RepositoryFolder,
	place: &ProjectPlace,
	request: &OpenRequest,
	file: &SettingFile,
) {
	let is_for_the_hooks = !request.setting.is_hook
		&& match file.origin {
			SettingOrigin::Root => false,
			SettingOrigin::Typed => file.path.is_relative(),
			SettingOrigin::Variable => true,
		}
		&& !place.root.join(FILE_NAME).exists();
	if is_for_the_hooks {
		let _: Option<()> = written(&repository.setting(), &file.path).ok();
	}
}

pub(crate) fn used_setting(repository: &RepositoryFolder) -> Option<PathBuf> {
	fs::read(repository.setting().join(NAME))
		.ok()
		.map(|name| PathBuf::from(OsString::from_vec(name)))
}

fn written(folder: &Path, path: &Path) -> io::Result<()> {
	fs::create_dir_all(folder)?;
	fs::write(folder.join(NAME), path.as_os_str().as_bytes())
}
