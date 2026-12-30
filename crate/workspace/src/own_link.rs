use std::ffi::OsStr;
use std::fs;
use std::io;
use std::iter;
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::symlink;
use std::path::{Component, Path, PathBuf};

use tree::EntryKind;

use crate::View;
use crate::followed_link::followed;
use crate::own_path::own_path;
use crate::project_path::project_path;

pub(crate) fn lead_into_snapshot(view: &View<'_>, snapshot: &Path) -> io::Result<()> {
	let link_list: Vec<&Path> = view
		.listing
		.tree
		.iter()
		.filter(|located| located.1.kind == EntryKind::Symlink)
		.map(|located| located.0)
		.collect();
	for (link, content) in link_list.iter().zip(view.read_list(&link_list)) {
		let text = content?.unwrap_or_default();
		if let Some(target) = relative_target(view, link, Path::new(OsStr::from_bytes(&text))) {
			let place = snapshot.join(link);
			fs::remove_file(&place)?;
			symlink(target, place)?;
		}
	}
	Ok(())
}

fn is_lost_in_a_snapshot(view: &View<'_>, own: &Path) -> bool {
	let tree = &view.listing.tree;
	let Some(end) = followed(view, own)
		.ok()
		.flatten()
		.and_then(|end| project_path(Path::new(""), &end))
		.filter(|end| !end.as_os_str().is_empty())
	else {
		return false;
	};
	let is_held =
		tree.contains(&end) || tree.has_folder(&end) || tree.submodule_around(&end).is_some();
	!is_held
		&& view
			.git
			.is_some_and(|git| git.has_shown_file(&end).is_ok_and(|is_shown| !is_shown))
}

fn relative_target(view: &View<'_>, link: &Path, target: &Path) -> Option<PathBuf> {
	let folder = link.parent()?;
	if project_path(folder, target).is_some() {
		return None;
	}
	let root = view.worktree;
	let own = own_path(root, &root.join(folder).join(target))
		.filter(|own| !is_lost_in_a_snapshot(view, own))?;
	let to_root = folder.components().map(|_| Component::ParentDir);
	Some(
		iter::once(Component::CurDir)
			.chain(to_root)
			.collect::<PathBuf>()
			.join(own),
	)
}
