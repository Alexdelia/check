use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::followed_link::LINK_LIMIT;

#[must_use]
pub fn own_path(root: &Path, path: &Path) -> Option<PathBuf> {
	let real_root = fs::canonicalize(root).ok();
	let mut whole = resolved(path)?;
	for _ in 0..LINK_LIMIT {
		let own = inside(root, &whole)
			.or_else(|| inside(real_root.as_deref()?, &with_real_folder(&whole)));
		if own.is_some() {
			return own;
		}
		let target = fs::read_link(&whole).ok()?;
		whole = resolved(&whole.parent()?.join(target))?;
	}
	None
}

fn inside(root: &Path, whole: &Path) -> Option<PathBuf> {
	whole.strip_prefix(root).map(Path::to_path_buf).ok()
}

fn resolved(path: &Path) -> Option<PathBuf> {
	path.components()
		.try_fold(PathBuf::new(), |mut whole, component| match component {
			Component::CurDir => Some(whole),
			Component::Normal(_) | Component::Prefix(_) | Component::RootDir => {
				whole.push(component);
				Some(whole)
			}
			Component::ParentDir => {
				let mut folder = fs::canonicalize(&whole).unwrap_or(whole);
				folder.pop().then_some(folder)
			}
		})
}

pub(crate) fn without_parent(path: PathBuf) -> PathBuf {
	resolved(&path).unwrap_or(path)
}

fn with_real_folder(path: &Path) -> PathBuf {
	path.ancestors()
		.skip(1)
		.find_map(|folder| {
			let real = fs::canonicalize(folder).ok()?;
			let rest = path.strip_prefix(folder).ok()?;
			Some(real.join(rest))
		})
		.unwrap_or_else(|| path.to_path_buf())
}
