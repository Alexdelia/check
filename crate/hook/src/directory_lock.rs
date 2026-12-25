use std::fs::File;
use std::path::Path;

pub(crate) fn directory_lock(directory: &Path) -> Option<File> {
	File::open(directory)
		.and_then(|file| file.lock().map(|()| file))
		.ok()
}
