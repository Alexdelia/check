use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use capture::{LocalFuture, on_thread};

use crate::FormatRequest;
use crate::judged_file::{JudgedFile, existing_folder};
use crate::relative_path::clean;

#[derive(Debug)]
pub(crate) struct ListPlace {
	pub folder: PathBuf,
	root_list: Vec<PathBuf>,
}

#[derive(Debug, Default)]
pub(crate) struct NamedSet {
	pub has_stranger: bool,
	pub path_set: BTreeSet<PathBuf>,
}

impl ListPlace {
	pub(crate) fn named_set(
		&self,
		root: &Path,
		stdout: &[u8],
		batch: &[Arc<JudgedFile>],
	) -> NamedSet {
		let folder = root.join(&self.folder);
		let mut named = NamedSet::default();
		for line in stdout.split(|byte| *byte == b'\n') {
			if line.trim_ascii().is_empty() {
				continue;
			}
			let absolute = clean(&folder.join(OsStr::from_bytes(line)));
			let known = self
				.root_list
				.iter()
				.filter_map(|start| absolute.strip_prefix(start).ok())
				.find(|path| batch.iter().any(|file| file.path == *path));
			match known {
				Some(path) => drop(named.path_set.insert(path.to_path_buf())),
				None => named.has_stranger = true,
			}
		}
		named
	}

	pub(crate) fn read<'run>(
		request: &'run FormatRequest<'run>,
		file_list: &'run [Arc<JudgedFile>],
	) -> LocalFuture<'run, Option<Self>> {
		let root = request.root.to_path_buf();
		let directory = request.check.directory.clone();
		let owned_list = file_list.to_vec();
		Box::pin(async move {
			on_thread(move || {
				let has_judged_content = owned_list.iter().all(|file| {
					fs::read(root.join(&file.path)).is_ok_and(|content| content == file.content)
				});
				has_judged_content.then(|| Self {
					folder: existing_folder(&root, &directory),
					root_list: [Some(clean(&root)), fs::canonicalize(&root).ok()]
						.into_iter()
						.flatten()
						.collect(),
				})
			})
			.await
			.ok()
			.flatten()
		})
	}
}
