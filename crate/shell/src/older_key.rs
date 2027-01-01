use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::time::SystemTime;

use crate::ShellRequest;
use crate::key_file::{ENVIRONMENT, KEPT, KeyFile, LOCK, name_list};

const KEPT_COUNT: usize = 15;

pub(crate) fn remove_older_key(request: &ShellRequest<'_>) {
	for key in stale_key_list(request) {
		KeyFile::new(request.directory, &key).remove_unused();
	}
}

fn key_of(name: &str) -> Option<&str> {
	[ENVIRONMENT, KEPT, LOCK]
		.iter()
		.find_map(|extension| name.strip_suffix(extension)?.strip_suffix('.'))
}

fn stale_key_list(request: &ShellRequest<'_>) -> Vec<String> {
	let key_set: BTreeSet<String> = name_list(request.directory)
		.iter()
		.filter_map(|name| key_of(name))
		.filter(|key| *key != request.key)
		.map(str::to_owned)
		.collect();
	let mut aged_list: Vec<(Option<SystemTime>, String)> = key_set
		.into_iter()
		.map(|key| (written_at(request.directory, &key), key))
		.collect();
	aged_list.sort_by(|left, right| right.cmp(left));
	aged_list
		.into_iter()
		.enumerate()
		.filter_map(|(position, (written, key))| {
			(position >= KEPT_COUNT || written.is_none()).then_some(key)
		})
		.collect()
}

fn written_at(directory: &Path, key: &str) -> Option<SystemTime> {
	let file = KeyFile::new(directory, key);
	[file.environment(), file.kept()]
		.iter()
		.filter_map(|path| fs::metadata(path).and_then(|known| known.modified()).ok())
		.max()
}
