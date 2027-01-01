use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use environment::ImportedSource;
use tree::{Tree, WorktreeListing};

const KEPT_BESIDE: &str = "git stash store $(git stash create) && git restore :/, commit, \
	then git restore --source=stash :/";

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ForeignCode {
	new_file: Option<PathBuf>,
	source: ImportedSource,
}

impl ForeignCode {
	pub(crate) fn find(
		imported_list: Vec<ImportedSource>,
		judged: &Tree,
		disk: &WorktreeListing,
	) -> Option<Self> {
		let changed_set = disk.tree.difference(judged);
		imported_list.into_iter().find_map(|source| {
			let reach_list = reached_list(&source.source, &changed_set, &disk.tree);
			let first = *reach_list.first()?;
			let is_new = |path: &Path| !judged.contains(path) && disk.untracked_set.contains(path);
			Some(Self {
				new_file: reach_list
					.iter()
					.all(|path| is_new(path))
					.then(|| first.to_path_buf()),
				source,
			})
		})
	}

	pub(crate) fn help(&self) -> String {
		self.new_file.as_ref().map_or_else(
			|| KEPT_BESIDE.to_owned(),
			|file| format!("git add {file}, or move it away", file = file.display()),
		)
	}

	pub(crate) fn message(&self) -> String {
		let place = if self.source.source.as_os_str().is_empty() {
			"the code".to_owned()
		} else {
			self.source.source.display().to_string()
		};
		format!(
			"not judged: {label} imports {place} of the worktree, not of the commit",
			label = self.source.label
		)
	}
}

fn reached_list<'set>(
	source: &Path,
	changed_set: &'set BTreeSet<PathBuf>,
	disk: &Tree,
) -> Vec<&'set Path> {
	let is_listed = disk.contains(source) || disk.has_folder(source);
	changed_set
		.iter()
		.map(PathBuf::as_path)
		.filter(|path| !is_listed || path.starts_with(source))
		.collect()
}
