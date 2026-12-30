use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use rewrite::Reader;
use tree::StagedFile;
use workspace::Workspace;

pub(crate) type ContentMap = BTreeMap<PathBuf, Vec<u8>>;

pub(crate) fn known_reader(known_map: Arc<ContentMap>, other: Reader) -> Reader {
	Arc::new(move |path: &Path| {
		known_map
			.get(path)
			.map_or_else(|| other(path), |content| Ok(Some(content.clone())))
	})
}

pub(crate) fn place_reader(root: &Path) -> Reader {
	let place = root.to_path_buf();
	Arc::new(move |path: &Path| regular_content(&place.join(path)))
}

pub(crate) fn stored_reader(
	workspace: &Workspace,
	encoded_set: &BTreeSet<PathBuf>,
	other: Reader,
) -> io::Result<Reader> {
	let view = workspace.view();
	let Some(git) = view
		.git
		.filter(|_| workspace.is_worktree() && !encoded_set.is_empty())
	else {
		return Ok(other);
	};
	let mut stored_map = ContentMap::new();
	for path in encoded_set {
		let Some(content) = regular_content(&workspace.root.join(path))? else {
			continue;
		};
		let file = StagedFile {
			content,
			is_executable: false,
			path: path.clone(),
		};
		if let Ok(mut form_list) = git.stored_form(&[file])
			&& let Some(form) = form_list.pop()
		{
			drop(stored_map.insert(path.clone(), form));
		}
	}
	Ok(known_reader(Arc::new(stored_map), other))
}

pub(crate) fn target_reader(workspace: &Workspace, path_list: &[PathBuf]) -> io::Result<Reader> {
	if workspace.is_worktree() {
		return Ok(place_reader(&workspace.root));
	}
	let known_list: Vec<&Path> = path_list.iter().map(PathBuf::as_path).collect();
	let content_map = path_list
		.iter()
		.cloned()
		.zip(workspace.view().read_list(&known_list))
		.map(|(path, read)| read.map(|content| (path, content)))
		.collect::<io::Result<BTreeMap<_, _>>>()?;
	Ok(Arc::new(move |path: &Path| {
		Ok(content_map.get(path).cloned().flatten())
	}))
}

fn regular_content(path: &Path) -> io::Result<Option<Vec<u8>>> {
	let read = fs::metadata(path).and_then(|metadata| {
		if metadata.is_file() {
			fs::read(path).map(Some)
		} else {
			Ok(None)
		}
	});
	match read {
		Err(error) if matches!(error.kind(), ErrorKind::NotADirectory | ErrorKind::NotFound) => {
			Ok(None)
		}
		other => other,
	}
}
