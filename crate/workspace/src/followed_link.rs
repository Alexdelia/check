use std::ffi::OsString;
use std::io;
use std::os::unix::ffi::OsStringExt as _;
use std::path::{Path, PathBuf};

use tree::{EntryKind, Tree};

use crate::View;
use crate::project_path::project_path;

pub(crate) const LINK_LIMIT: usize = 40;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct FollowedLink {
	pub link: PathBuf,
	pub target: PathBuf,
}

impl FollowedLink {
	pub(crate) fn of(view: &View<'_>, path: &Path) -> io::Result<Option<Self>> {
		let Some(inner) = project_path(Path::new(""), path) else {
			return Ok(None);
		};
		let Some(link) = first_link(&view.listing.tree, &inner) else {
			return Ok(None);
		};
		let text = view.read(link)?.unwrap_or_default();
		let place = link.parent().unwrap_or(link).join(OsString::from_vec(text));
		let target = match inner.strip_prefix(link) {
			Ok(rest) if !rest.as_os_str().is_empty() => place.join(rest),
			Err(_) | Ok(_) => place,
		};
		Ok(Some(Self {
			link: link.to_path_buf(),
			target,
		}))
	}
}

fn first_link<'path>(tree: &Tree, path: &'path Path) -> Option<&'path Path> {
	path.ancestors()
		.filter(|part| {
			tree.get(part)
				.is_some_and(|entry| entry.kind == EntryKind::Symlink)
		})
		.last()
}

pub(crate) fn read_followed(view: &View<'_>, path: &Path) -> io::Result<Option<Vec<u8>>> {
	let mut current = path.to_path_buf();
	for _ in 0..LINK_LIMIT {
		let Some(followed) = FollowedLink::of(view, &current)? else {
			return view.read(&current);
		};
		current = followed.target;
	}
	Ok(None)
}
