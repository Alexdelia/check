use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::checkout_form::clean_id_list;
use crate::disk::{self, OnDisk};
use crate::{Entry, EntryKind, Git, GitError, ObjectId, StagedFile, Tree, parallel};

struct Candidate {
	file: StagedFile,
	id: ObjectId,
}

impl Candidate {
	fn holds_raw(&self) -> bool {
		ObjectId::of_blob(self.id.format(), &self.file.content) == self.id
	}

	fn read(git: &Git<'_>, root: &Path, path: &Path, entry: Entry) -> Result<Option<Self>, GitError> {
		let found = GitError::at(path, |own| disk::read(root, own))?;
		let OnDisk::Content(content, on_disk) = found else {
			return Ok(None);
		};
		let kind = git.kind_by_mode(on_disk, Some(entry.kind));
		let is_regular = matches!(kind, EntryKind::Executable | EntryKind::File);
		Ok((is_regular && kind == entry.kind).then(|| Self {
			file: StagedFile {
				content,
				is_executable: kind == EntryKind::Executable,
				path: path.to_path_buf(),
			},
			id: entry.id,
		}))
	}
}

pub(crate) fn unmoved_map(
	git: &Git<'_>,
	index_file: Option<&Path>,
	judged: &Tree,
	path_list: &[PathBuf],
) -> Result<BTreeMap<PathBuf, Vec<u8>>, GitError> {
	if path_list.is_empty() {
		return Ok(BTreeMap::new());
	}
	let index = git.index_tree(index_file)?;
	let file_list = unmoved_list(git, path_list, |path| {
		index
			.get(path)
			.filter(|entry| judged.get(path) == Some(*entry))
			.copied()
	})?;
	Ok(file_list
		.into_iter()
		.map(|file| (file.path, file.content))
		.collect())
}

pub(crate) fn unmoved_set(
	git: &Git<'_>,
	judged: &Tree,
	path_list: &[PathBuf],
) -> Result<BTreeSet<PathBuf>, GitError> {
	let file_list = unmoved_list(git, path_list, |path| judged.get(path).copied())?;
	Ok(file_list.into_iter().map(|file| file.path).collect())
}

fn unmoved_list(
	git: &Git<'_>,
	path_list: &[PathBuf],
	wanted: impl Fn(&Path) -> Option<Entry> + Sync,
) -> Result<Vec<StagedFile>, GitError> {
	let root = git.root().ok_or_else(|| GitError::WithoutWorktree {
		git_dir: git.git_dir().to_path_buf(),
	})?;
	let candidate_list: Vec<Candidate> = parallel::map(path_list, |path| {
		wanted(path).map_or(Ok(None), |entry| Candidate::read(git, root, path, entry))
	})
	.into_iter()
	.filter_map(Result::transpose)
	.collect::<Result<_, _>>()?;
	let (same_list, other_list): (Vec<Candidate>, Vec<Candidate>) =
		candidate_list.into_iter().partition(Candidate::holds_raw);
	let (file_list, wanted_list): (Vec<StagedFile>, Vec<ObjectId>) = other_list
		.into_iter()
		.map(|candidate| (candidate.file, candidate.id))
		.unzip();
	let clean_list = clean_id_list(git, &file_list)?;
	let filtered = file_list
		.into_iter()
		.zip(wanted_list)
		.zip(clean_list)
		.filter(|((_, known), clean)| known == clean)
		.map(|((file, _), _)| file);
	Ok(same_list
		.into_iter()
		.map(|candidate| candidate.file)
		.chain(filtered)
		.collect())
}
