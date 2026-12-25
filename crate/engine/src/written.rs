use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use capture::{LocalFuture, on_thread};
use rewrite::{Applied, ApplyPlace, FileChange};
use tree::{EntryKind, StagedFile, Tree};
use workspace::Workspace;

#[derive(Debug, Default)]
pub(crate) struct Written {
	pub change_list: Vec<FileChange>,
	pub warning_list: Vec<String>,
}

impl Written {
	pub(crate) fn of(change_list: Vec<FileChange>, place: ApplyPlace<'_>) -> Self {
		let end_list = FileChange::apply_list(&change_list, place);
		let mut written = Self::default();
		for (change, end) in change_list.into_iter().zip(end_list) {
			let path = change.path.display();
			let warning = match end {
				Ok(Applied::HardLinked) => format!("not repaired: {path} has other hard links"),
				Ok(Applied::Moved) => format!("{path} changed during the repair: left alone"),
				Ok(Applied::Written) => {
					written.change_list.push(change);
					continue;
				}
				Err(error) => format!("cannot repair {path}: {error}"),
			};
			written.warning_list.push(warning);
		}
		written
	}

	pub(crate) fn path_list(&self) -> Vec<PathBuf> {
		self.change_list
			.iter()
			.map(|change| change.path.clone())
			.collect()
	}

	pub(crate) fn staged<'call>(
		&'call self,
		workspace: &'call Arc<Workspace>,
		index_file: Option<&'call Path>,
	) -> LocalFuture<'call, io::Result<()>> {
		Box::pin(async move {
			let index = index_file.map(Path::to_path_buf);
			let place = Arc::clone(workspace);
			let staged_list: Vec<StagedFile> = self
				.change_list
				.iter()
				.map(|change| staged_file(change, &workspace.listing.tree))
				.collect();
			on_thread(move || {
				place.git.as_ref().map_or(Ok(()), |git| {
					git.stage(index.as_deref(), &staged_list)
						.map_err(io::Error::other)
				})
			})
			.await?
		})
	}
}

fn staged_file(change: &FileChange, tree: &Tree) -> StagedFile {
	StagedFile {
		content: change.content.clone(),
		is_executable: tree
			.get(&change.path)
			.is_some_and(|entry| entry.kind == EntryKind::Executable),
		path: change.path.clone(),
	}
}
