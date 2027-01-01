use std::fs;
use std::path::Path;

use trace::{Access, Trace};
use tree::EntryKind;
use workspace::View;

pub(crate) fn with_whole_tree(trace: &Trace, view: &View<'_>) -> Result<Trace, String> {
	let mut whole = trace.clone();
	for (path, entry) in view.listing.tree.iter() {
		if entry.kind == EntryKind::Submodule {
			return Err(format!(
				"what it reads in the submodule {path} is not known",
				path = path.display()
			));
		}
		let file = view.place.join(path);
		let access = if fs::metadata(&file).is_ok() {
			Access::Read
		} else {
			Access::Absent
		};
		add(&mut whole, &file, access);
		for folder in path.ancestors().skip(1) {
			add(&mut whole, &view.place.join(folder), Access::List);
		}
	}
	Ok(whole)
}

fn add(trace: &mut Trace, path: &Path, access: Access) {
	let known = trace.access_map.get(path).copied();
	let _: Option<Access> = trace.access_map.insert(
		path.to_path_buf(),
		known.map_or(access, |used| used.stronger(access)),
	);
}
