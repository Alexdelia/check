use std::cell::RefCell;
use std::collections::VecDeque;
use std::ptr;

use finding::ProjectFile;
use tree::WorktreeListing;

const KEPT_LIMIT: usize = 4;

#[derive(Debug, Default)]
pub(crate) struct ProjectFileShare {
	kept: RefCell<VecDeque<(*const WorktreeListing, ProjectFile)>>,
}

impl ProjectFileShare {
	pub(crate) fn of<L>(&self, listing: L) -> ProjectFile
	where
		L: AsRef<WorktreeListing> + Send + Sync + 'static,
	{
		let address = ptr::from_ref(listing.as_ref());
		let mut kept = self.kept.borrow_mut();
		if let Some((_, known)) = kept.iter().find(|(other, _)| ptr::eq(*other, address)) {
			return known.clone();
		}
		let project_file = ProjectFile::new(move || {
			let tree = &listing.as_ref().tree;
			tree.iter().map(|(path, _)| path.to_path_buf()).collect()
		});
		if kept.len() >= KEPT_LIMIT {
			drop(kept.pop_front());
		}
		kept.push_back((address, project_file.clone()));
		project_file
	}
}
