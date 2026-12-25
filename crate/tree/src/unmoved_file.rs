use std::collections::BTreeMap;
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

	fn read(root: &Path, path: &Path, entry: Entry) -> Result<Option<Self>, GitError> {
		let found = GitError::at(path, |own| disk::read(root, own))?;
		let OnDisk::Content(content, kind) = found else {
			return Ok(None);
		};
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
	let root = git.root().ok_or_else(|| GitError::WithoutWorktree {
		git_dir: git.git_dir().to_path_buf(),
	})?;
	let index = git.index_tree(index_file)?;
	let candidate_list: Vec<Candidate> = parallel::map(path_list, |path| {
		index
			.get(path)
			.filter(|entry| judged.get(path) == Some(*entry))
			.map_or(Ok(None), |entry| Candidate::read(root, path, *entry))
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
		.filter(|((_, wanted), clean)| wanted == clean)
		.map(|((file, _), _)| file);
	Ok(same_list
		.into_iter()
		.map(|candidate| candidate.file)
		.chain(filtered)
		.map(|file| (file.path, file.content))
		.collect())
}
