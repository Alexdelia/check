use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use tree::ObjectId;

use crate::View;
use crate::scan_store::ScanStore;

#[derive(Debug, Default)]
pub(crate) struct SharedContent {
	content_map: Mutex<HashMap<ObjectId, Vec<u8>>>,
	scan_folder: Option<PathBuf>,
}

impl SharedContent {
	pub(crate) fn new(scan_folder: PathBuf) -> Self {
		Self {
			scan_folder: Some(scan_folder),
			..Self::default()
		}
	}

	pub(crate) fn read_list(
		&self,
		view: &View<'_>,
		path_list: &[&Path],
	) -> Vec<io::Result<Option<Vec<u8>>>> {
		let mut content_map = self
			.content_map
			.lock()
			.unwrap_or_else(PoisonError::into_inner);
		let known_list: Vec<Option<Vec<u8>>> = path_list
			.iter()
			.map(|path| content_map.get(&object_id(view, path)?).cloned())
			.collect();
		let missing_list: Vec<&Path> = path_list
			.iter()
			.zip(&known_list)
			.filter(|pair| pair.1.is_none())
			.map(|pair| *pair.0)
			.collect();
		let read_list = view.read_list(&missing_list);
		content_map.extend(
			missing_list
				.iter()
				.zip(&read_list)
				.filter_map(|(path, read)| {
					let content = read.as_ref().ok()?.as_ref()?;
					Some((object_id(view, path)?, content.clone()))
				}),
		);
		drop(content_map);
		let mut fresh_list = read_list.into_iter();
		known_list
			.into_iter()
			.map(|known| {
				known.map_or_else(
					|| fresh_list.next().unwrap_or(Ok(None)),
					|content| Ok(Some(content)),
				)
			})
			.collect()
	}

	pub(crate) fn scan_store<'store>(&'store self, view: &View<'store>) -> ScanStore<'store> {
		ScanStore {
			folder: self.scan_folder.as_deref(),
			view: *view,
		}
	}
}

fn object_id(view: &View<'_>, path: &Path) -> Option<ObjectId> {
	view.listing.tree.get(path).map(|entry| entry.id)
}
