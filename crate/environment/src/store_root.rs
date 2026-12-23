use std::fs;
use std::iter;
use std::path::{Component, Path, PathBuf};

const FOLLOWED_LIMIT: usize = 40;

fn followed(link: &Path) -> Option<PathBuf> {
	let target = fs::read_link(link).ok()?;
	placed(&link.parent()?.join(target))
}

fn placed(path: &Path) -> Option<PathBuf> {
	let folder = fs::canonicalize(path.parent()?).ok()?;
	Some(folder.join(path.file_name()?))
}

pub(crate) fn root_name(path: &Path, store_folder: &Path) -> Option<String> {
	match path.strip_prefix(store_folder).ok()?.components().next()? {
		Component::Normal(name) => Some(name.to_string_lossy().into_owned()),
		_ => None,
	}
}

pub(crate) fn root_text(path: &Path, real: &Path, store_folder: &Path) -> Option<String> {
	let last = root_name(real, store_folder)?;
	let first = iter::successors(placed(path), |link| followed(link))
		.take(FOLLOWED_LIMIT)
		.find_map(|link| root_name(&link, store_folder))
		.filter(|first| *first != last);
	Some(first.map_or_else(|| last.clone(), |first| format!("{first} {last}")))
}
