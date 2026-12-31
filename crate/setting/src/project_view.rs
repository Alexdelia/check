use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::{fmt, io};

use toml::Table;

use crate::formatted_source::{FormattedSource, formatted_source};
use crate::glob_text::literal_glob;
use crate::manifest::{MANIFEST, parsed};
use crate::named_path::SourceScan;
use crate::scan_memory::remembered_scan;
use crate::{AbsentFile, FILE_NAME, FileRule, Listing, NixSetting, ScanMemory};

const EVERY_FILE: &str = "**";
const ROOT_SIGN: char = '/';

type Absence<'project> = &'project dyn Fn(&Path) -> Option<AbsentFile>;
type DiskName<'project> = &'project dyn Fn(&Path) -> Vec<OsString>;
type ExcludeList = &'static [&'static str];
type OwnPath<'project> = &'project dyn Fn(&Path) -> Option<PathBuf>;
pub(crate) type Read<'read> = &'read dyn Fn(&Path) -> io::Result<Option<String>>;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum NameScope {
	AnyFile,
	LeftOut(ExcludeList),
}

pub struct ProjectView<'project> {
	absence: Option<Absence<'project>>,
	disk_name: Option<DiskName<'project>>,
	formatted_map: RefCell<BTreeMap<PathBuf, Option<Rc<FormattedSource>>>>,
	listing: Option<Listing<'project>>,
	manifest_map: OnceCell<BTreeMap<PathBuf, Table>>,
	memory: Option<&'project dyn ScanMemory>,
	nix_setting: Option<&'project NixSetting>,
	own_path: Option<OwnPath<'project>>,
	read: Read<'project>,
	scan_map: RefCell<BTreeMap<NameScope, Rc<SourceScan>>>,
	setting_file_set: BTreeSet<PathBuf>,
}

impl<'project> ProjectView<'project> {
	pub(crate) fn absent_file(&self, path: &Path) -> Option<AbsentFile> {
		self.absence?(path)
	}

	pub(crate) fn any_manifest(&self, directory: &Path) -> Option<Table> {
		self.manifest(directory).or_else(|| {
			let text = self.read(&directory.join(MANIFEST)).ok().flatten()?;
			parsed(&text)
		})
	}

	pub(crate) fn disk_name_list(&self, folder: &Path) -> Vec<OsString> {
		self.disk_name
			.map_or_else(Vec::new, |disk_name| disk_name(folder))
	}

	pub(crate) fn formatted_source(&self, directory: &Path) -> Option<Rc<FormattedSource>> {
		if let Some(known) = self.formatted_map.borrow().get(directory) {
			return known.clone();
		}
		let found = formatted_source(self, directory).map(Rc::new);
		drop(
			self.formatted_map
				.borrow_mut()
				.insert(directory.to_path_buf(), found.clone()),
		);
		found
	}

	pub(crate) const fn is_listed(&self) -> bool {
		self.listing.is_some()
	}

	fn kept(&self, exclude: ExcludeList) -> FileRule {
		let setting_glob_list = self
			.setting_file_set
			.iter()
			.filter(|_| leaves_setting_out(exclude))
			.filter_map(|path| literal_glob(path));
		let exclude_list: Vec<String> = exclude
			.iter()
			.map(|&text| text.to_owned())
			.chain(setting_glob_list)
			.collect();
		FileRule::new(&[EVERY_FILE.to_owned()], &exclude_list).unwrap_or_default()
	}

	pub(crate) fn left_out_setting_set(&self, exclude: ExcludeList) -> Arc<BTreeSet<PathBuf>> {
		if self.setting_file_set.is_empty() || !leaves_setting_out(exclude) {
			return Arc::default();
		}
		let kept = self.kept(exclude);
		Arc::new(
			self.setting_file_set
				.iter()
				.filter(|path| !kept.selects(path))
				.cloned()
				.collect(),
		)
	}

	pub(crate) fn listed_manifest_map(&self) -> Option<&BTreeMap<PathBuf, Table>> {
		let listing = self.listing?;
		Some(self.manifest_map.get_or_init(|| manifest_map(&listing)))
	}

	pub(crate) const fn listing(&self) -> Option<Listing<'project>> {
		self.listing
	}

	pub(crate) fn lists_manifest(&self, directory: &Path) -> bool {
		self.listed_manifest_map()
			.is_some_and(|manifest_map| manifest_map.contains_key(directory))
	}

	pub(crate) fn manifest(&self, directory: &Path) -> Option<Table> {
		if let Some(manifest_map) = self.listed_manifest_map() {
			return manifest_map.get(directory).cloned();
		}
		let text = self.read(&directory.join(MANIFEST)).ok().flatten()?;
		parsed(&text)
	}

	pub(crate) const fn memory(&self) -> Option<&'project dyn ScanMemory> {
		self.memory
	}

	#[must_use]
	pub const fn new(read: Read<'project>, listing: Option<Listing<'project>>) -> Self {
		Self {
			absence: None,
			disk_name: None,
			formatted_map: RefCell::new(BTreeMap::new()),
			listing,
			manifest_map: OnceCell::new(),
			memory: None,
			nix_setting: None,
			own_path: None,
			read,
			scan_map: RefCell::new(BTreeMap::new()),
			setting_file_set: BTreeSet::new(),
		}
	}

	pub(crate) const fn nix_setting(&self) -> Option<&'project NixSetting> {
		self.nix_setting
	}

	pub(crate) fn own_path(&self, path: &Path) -> Option<PathBuf> {
		self.own_path?(path)
	}

	pub(crate) fn path_list(&self) -> &'project [&'project Path] {
		self.listing.map_or(&[], |listing| listing.path_list)
	}

	pub(crate) fn read(&self, path: &Path) -> io::Result<Option<String>> {
		(self.read)(path)
	}

	pub(crate) fn source_scan(&self, scope: NameScope) -> Rc<SourceScan> {
		let Some(listing) = self.listing.as_ref() else {
			return Rc::default();
		};
		Rc::clone(self.scan_map.borrow_mut().entry(scope).or_insert_with(|| {
			Rc::new(match scope {
				NameScope::AnyFile => {
					remembered_scan(listing, self.memory, listing.path_list, true)
				}
				NameScope::LeftOut(exclude) => {
					let left_out = left_out_list(listing, &self.kept(exclude));
					remembered_scan(listing, self.memory, &left_out, false)
				}
			})
		}))
	}

	pub(crate) fn text_list(&self, selects: impl Fn(&Path) -> bool) -> Vec<(PathBuf, String)> {
		let Some(listing) = self.listing else {
			return Vec::new();
		};
		let path_list: Vec<&Path> = listing
			.path_list
			.iter()
			.copied()
			.filter(|path| selects(path))
			.collect();
		(listing.read_list)(&path_list)
			.into_iter()
			.zip(path_list)
			.filter_map(|(content, path)| {
				let text = String::from_utf8(content?).ok()?;
				Some((path.to_path_buf(), text))
			})
			.collect()
	}

	#[must_use]
	pub fn with_absence(self, absence: Absence<'project>) -> Self {
		Self {
			absence: Some(absence),
			..self
		}
	}

	#[must_use]
	pub fn with_disk_name(self, disk_name: DiskName<'project>) -> Self {
		Self {
			disk_name: Some(disk_name),
			..self
		}
	}

	#[must_use]
	pub fn with_memory(self, memory: &'project dyn ScanMemory) -> Self {
		Self {
			memory: Some(memory),
			..self
		}
	}

	#[must_use]
	pub fn with_nix_setting(self, nix_setting: Option<&'project NixSetting>) -> Self {
		Self {
			nix_setting,
			..self
		}
	}

	#[must_use]
	pub fn with_own_path(self, own_path: OwnPath<'project>) -> Self {
		Self {
			own_path: Some(own_path),
			..self
		}
	}

	pub(crate) fn with_setting_file_list(self, source_list: &[PathBuf]) -> Self {
		let followed = source_list.iter().filter_map(|path| self.own_path(path));
		let setting_file_set = source_list
			.iter()
			.cloned()
			.chain(followed)
			.filter(|path| path.is_relative() && path != Path::new(FILE_NAME))
			.collect();
		Self {
			setting_file_set,
			..self
		}
	}
}

impl fmt::Debug for ProjectView<'_> {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("ProjectView")
			.field("listing", &self.listing)
			.finish_non_exhaustive()
	}
}

fn leaves_setting_out(exclude: &[&str]) -> bool {
	exclude
		.iter()
		.any(|text| text.strip_prefix(ROOT_SIGN) == Some(FILE_NAME))
}

fn left_out_list<'listing>(listing: &Listing<'listing>, kept: &FileRule) -> Vec<&'listing Path> {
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
