use std::cell::{OnceCell, RefCell};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::{fmt, io};

use toml::Table;

use crate::manifest::{MANIFEST, parsed};
use crate::named_path::{NamedPath, named_list};
use crate::{FileRule, Listing};

type ExcludeList = &'static [&'static str];
pub(crate) type Read<'read> = &'read dyn Fn(&Path) -> io::Result<Option<String>>;

pub struct ProjectView<'project> {
	listing: Option<Listing<'project>>,
	manifest_map: OnceCell<BTreeMap<PathBuf, Table>>,
	named_map: RefCell<BTreeMap<ExcludeList, Rc<[NamedPath]>>>,
	read: Read<'project>,
}

impl<'project> ProjectView<'project> {
	pub(crate) const fn is_listed(&self) -> bool {
		self.listing.is_some()
	}

	pub(crate) fn listed_manifest_map(&self) -> Option<&BTreeMap<PathBuf, Table>> {
		let listing = self.listing?;
		Some(self.manifest_map.get_or_init(|| manifest_map(&listing)))
	}

	pub(crate) fn manifest(&self, directory: &Path) -> Option<Table> {
		if let Some(manifest_map) = self.listed_manifest_map() {
			return manifest_map.get(directory).cloned();
		}
		let text = self.read(&directory.join(MANIFEST)).ok().flatten()?;
		parsed(&text)
	}

	pub(crate) fn named_list(&self, exclude: ExcludeList) -> Rc<[NamedPath]> {
		let Some(listing) = self.listing.as_ref() else {
			return Rc::default();
		};
		Rc::clone(
			self.named_map
				.borrow_mut()
				.entry(exclude)
				.or_insert_with(|| named_list(listing, &left_out_list(listing, exclude)).into()),
		)
	}

	pub(crate) const fn new(read: Read<'project>, listing: Option<Listing<'project>>) -> Self {
		Self {
			listing,
			manifest_map: OnceCell::new(),
			named_map: RefCell::new(BTreeMap::new()),
			read,
		}
	}

	pub(crate) fn path_list(&self) -> &'project [&'project Path] {
		self.listing.map_or(&[], |listing| listing.path_list)
	}

	pub(crate) fn read(&self, path: &Path) -> io::Result<Option<String>> {
		(self.read)(path)
	}
}

impl fmt::Debug for ProjectView<'_> {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("ProjectView")
			.field("listing", &self.listing)
			.finish_non_exhaustive()
	}
}

fn left_out_list<'listing>(
	listing: &Listing<'listing>,
	exclude: ExcludeList,
) -> Vec<&'listing Path> {
	let exclude_list: Vec<String> = exclude.iter().map(|&text| text.to_owned()).collect();
	let kept = FileRule::new(&["**".to_owned()], &exclude_list).unwrap_or_default();
	listing
		.path_list
		.iter()
		.copied()
		.filter(|path| !kept.selects(path))
		.collect()
}

fn manifest_map(listing: &Listing<'_>) -> BTreeMap<PathBuf, Table> {
	let path_list: Vec<&Path> = listing
		.path_list
		.iter()
		.copied()
		.filter(|path| path.file_name().is_some_and(|name| name == MANIFEST))
		.collect();
	(listing.read_list)(&path_list)
		.into_iter()
		.zip(&path_list)
		.filter_map(|(content, path)| {
			let text = String::from_utf8(content?).ok()?;
			Some((path.parent()?.to_path_buf(), parsed(&text)?))
		})
		.collect()
}
