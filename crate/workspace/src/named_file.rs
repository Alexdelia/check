use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};

use tree::EntryKind;

use crate::View;
use crate::followed_link::{FollowedLink, LINK_LIMIT};
use crate::nix_binding::NixBinding;
use crate::nix_literal::nix_literal_list;
use crate::project_path::project_path;

pub(crate) fn add_named_file(view: &View<'_>, file_set: &mut BTreeSet<PathBuf>) -> io::Result<()> {
	let mut folder_set = BTreeSet::new();
	let mut named_set = named_set(view, file_set)?;
	for _ in 0..LINK_LIMIT {
		let mut target_set = BTreeSet::new();
		for named in named_set {
			if let Some(followed) = FollowedLink::of(view, &named)? {
				target_set.extend(inner_path(Path::new(""), &followed.target));
				file_set.extend([followed.link]);
			} else if view.listing.tree.contains(&named) {
				file_set.extend([named]);
			} else {
				folder_set.extend([named]);
			}
		}
		named_set = target_set;
	}
	file_set.extend(
		view.listing
			.tree
			.iter()
			.map(|located| located.0)
			.filter(|path| {
				path.ancestors()
					.skip(1)
					.any(|folder| folder_set.contains(folder))
			})
			.map(Path::to_path_buf),
	);
	Ok(())
}

fn inner_path(folder: &Path, relative: &Path) -> Option<PathBuf> {
	project_path(folder, relative).filter(|path| !path.as_os_str().is_empty())
}

pub(crate) fn is_nix(path: &Path) -> bool {
	path.extension().is_some_and(|kind| kind == "nix")
}

fn named_set(view: &View<'_>, file_set: &BTreeSet<PathBuf>) -> io::Result<BTreeSet<PathBuf>> {
	let is_symlink = |path: &Path| {
		view.listing
			.tree
			.get(path)
			.is_some_and(|entry| entry.kind == EntryKind::Symlink)
	};
	let (link_list, plain_list): (Vec<&Path>, Vec<&Path>) = file_set
		.iter()
		.map(PathBuf::as_path)
		.partition(|path| is_symlink(path));
	let nix_list: Vec<&Path> = plain_list.into_iter().filter(|path| is_nix(path)).collect();
	let mut named_set: BTreeSet<PathBuf> = link_list.into_iter().map(Path::to_path_buf).collect();
	let content_list = view
		.read_list(&nix_list)
		.into_iter()
		.map(|content| Ok(content?.unwrap_or_default()))
		.collect::<io::Result<Vec<Vec<u8>>>>()?;
	let mut shared = NixBinding::default();
	for content in &content_list {
		shared.extend(NixBinding::of(content));
	}
	for (path, content) in nix_list.iter().zip(&content_list) {
		let beside = path.parent().unwrap_or(path);
		named_set.extend(
			nix_literal_list(content, &shared)
				.iter()
				.filter_map(|literal| {
					let folder = if literal.is_from_root {
						Path::new("")
					} else {
						beside
					};
					project_path(folder, &literal.path)
						.filter(|named| literal.is_joined || !named.as_os_str().is_empty())
				}),
		);
	}
	Ok(named_set)
}
