use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use capture::{LocalFuture, on_thread};
use jiff::Timestamp;
use once::{Key, KeyEncoder, Store};
use verdict::VerdictStore;
use workspace::CacheFolder;

use crate::check_run::CheckRun;

const DOMAIN: &str = "file that nothing compiles";
const VERSION: u32 = 1;

pub fn idle_source_list(
	cache: &CacheFolder,
	root: &Path,
	now: Timestamp,
) -> io::Result<Option<Vec<PathBuf>>> {
	let store = VerdictStore::new(Store::open(&cache.verdict()));
	let found = store.path_set(&key(root), now)?;
	Ok(found.map(|path_set| {
		path_set
			.into_iter()
			.filter(|path| root.join(path).is_file())
			.collect()
	}))
}

pub(crate) fn keep_idle_list<'call>(
	run: &'call CheckRun<'call>,
	path_set: &BTreeSet<PathBuf>,
) -> LocalFuture<'call, io::Result<()>> {
	let store = run.opened.store.clone();
	let key = key(&run.opened.workspace.root);
	let kept = path_set.clone();
	Box::pin(async move { on_thread(move || store.keep_path_set(&key, &kept)).await? })
}

pub(crate) fn key(root: &Path) -> Key {
	let mut encoder = KeyEncoder::new(DOMAIN, VERSION);
	let real = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
	encoder.push_byte_list(real.as_os_str().as_bytes());
	encoder.key()
}
