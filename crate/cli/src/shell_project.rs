use std::fs;
use std::path::Path;

use workspace::ProjectPlace;

use crate::process_host::ProcessHost;

const DIGEST_LENGTH: usize = 32;

pub(crate) fn is_of_this_project(shell_file: &Path, host: &ProcessHost) -> bool {
	let directory = &host.caller.directory;
	ProjectPlace::around(host.capture, directory, &host.setting_request(None))
		.is_ok_and(|place| lies_above(shell_file, directory, &place.root))
}

pub(crate) fn lies_above(shell_file: &Path, directory: &Path, root: &Path) -> bool {
	let Some(name) = own_name(shell_file) else {
		return false;
	};
	let Ok(content) = fs::read(shell_file) else {
		return false;
	};
	let is_same = |folder: &Path| fs::read(folder.join(name)).is_ok_and(|found| found == content);
	let real = |path: &Path| fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
	let top = real(root);
	real(directory)
		.ancestors()
		.take_while(|folder| folder.starts_with(&top))
		.any(is_same)
}

fn own_name(shell_file: &Path) -> Option<&str> {
	let name = shell_file.file_name()?.to_str()?;
	Some(match name.split_once('-') {
		Some((digest, own)) if digest.len() == DIGEST_LENGTH => own,
		_ => name,
	})
}
