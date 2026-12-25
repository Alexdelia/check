use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use once::{Key, KeyEncoder};
use tree::EntryKind;

use crate::TestRequest;
use crate::disk_input::DiskInput;
use crate::document_reach::DocumentReach;
use crate::workspace::{Package, Workspace};

const BUILD_SCRIPT: &str = "build.rs";
const DOMAIN: &str = "check-rust-input";
const SOURCE_FOLDER: &str = "src";
const VERSION: u32 = 3;

pub(crate) struct InputSource<'run> {
	pub compiled_set: &'run BTreeSet<PathBuf>,
	pub disk: &'run DiskInput,
	pub request: &'run TestRequest<'run>,
	pub root: &'run Path,
	pub workspace: &'run Workspace,
}

#[derive(Debug)]
struct FolderEncoder {
	data: KeyEncoder,
	own: KeyEncoder,
}

#[derive(Debug)]
pub(crate) struct InputDigest {
	pub digest_map: BTreeMap<PathBuf, FolderDigest>,
	pub document: DocumentReach,
	pub path_list: Vec<PathBuf>,
	pub shared: Key,
}

#[derive(Debug)]
pub(crate) struct FolderDigest {
	pub data: Key,
	pub own: Key,
}

struct DigestBuilder<'run> {
	built_set: BTreeSet<PathBuf>,
	document_list: Vec<(PathBuf, Key)>,
	encoder_map: BTreeMap<PathBuf, FolderEncoder>,
	path_list: Vec<PathBuf>,
	shared: KeyEncoder,
	source: &'run InputSource<'run>,
}

struct InputFile<'run> {
	disk: &'run DiskInput,
	kind: EntryKind,
	path: &'run Path,
}

impl FolderEncoder {
	fn finish(&self) -> FolderDigest {
		FolderDigest {
			data: self.data.key(),
			own: self.own.key(),
		}
	}

	fn new() -> Self {
		Self {
			data: KeyEncoder::new(DOMAIN, VERSION),
			own: KeyEncoder::new(DOMAIN, VERSION),
		}
	}
}

impl InputFile<'_> {
	fn key(&self) -> Key {
		let mut encoder = KeyEncoder::new(DOMAIN, VERSION);
		self.push(&mut encoder);
		encoder.key()
	}

	fn push(&self, encoder: &mut KeyEncoder) {
		encoder.push_byte_list(self.path.as_os_str().as_bytes());
		encoder.push_count(kind_number(self.kind));
		match self.disk.id(self.path) {
			Some(id) => encoder.push_byte_list(id.as_bytes()),
			None => encoder.push_byte_list(&[]),
		}
	}
}

impl InputDigest {
	pub(crate) fn key(&self, workspace: &Workspace, package: &Package) -> Key {
		let mut encoder = KeyEncoder::new(DOMAIN, VERSION);
		encoder.push_key(&self.shared);
		if let Some(digest) = self.digest_map.get(&package.directory) {
			encoder.push_key(&digest.own);
		}
		let dependency_list = workspace.dependency_closure(package);
		for key in self.document.key_list(package, &dependency_list) {
			encoder.push_key(key);
		}
		for dependency in dependency_list {
			if let Some(digest) = self.digest_map.get(&dependency.directory) {
				encoder.push_text(&dependency.name);
				encoder.push_key(&digest.data);
			}
		}
		encoder.key()
	}

	pub(crate) fn read(source: &InputSource<'_>) -> Self {
		let mut builder = DigestBuilder::new(source);
		for (path, entry) in source.request.tree.iter() {
			if (source.request.input)(path) {
				builder.add(path, entry.kind);
			}
		}
		Self {
			digest_map: builder
				.encoder_map
				.into_iter()
				.map(|(folder, encoder)| (folder, encoder.finish()))
				.collect(),
			document: DocumentReach::read(source, builder.document_list),
			path_list: builder.path_list,
			shared: builder.shared.key(),
		}
	}
}

impl<'run> DigestBuilder<'run> {
	fn add(&mut self, path: &Path, kind: EntryKind) {
		let place = self.source.root.join(path);
		let owner_list = owner_list(&place, &self.encoder_map);
		let owner = owner_list.first();
		if owner.is_some_and(|folder| self.is_code(&place, folder)) {
			return;
		}
		self.path_list.push(path.to_path_buf());
		let file = InputFile {
			disk: self.source.disk,
			kind,
			path,
		};
		if owner.is_none_or(|folder| self.source.is_top(folder)) {
			if (self.source.request.document)(path) {
				self.document_list.push((path.to_path_buf(), file.key()));
			} else {
				file.push(&mut self.shared);
			}
		}
		let is_compiled = self.source.compiled_set.contains(&place);
		for (depth, folder) in owner_list.iter().enumerate() {
			let is_outer = depth > 0;
			if is_outer && (is_compiled || self.source.is_top(folder)) {
				continue;
			}
			if let Some(encoder) = self.encoder_map.get_mut(folder) {
				file.push(&mut encoder.own);
				if is_outer || !is_rust(path) || is_code_place(&place, folder) {
					file.push(&mut encoder.data);
				}
			}
		}
	}

	fn is_code(&self, place: &Path, folder: &Path) -> bool {
		is_code_place(place, folder)
			&& (self.source.compiled_set.contains(place) || !self.built_set.contains(folder))
	}

	fn new(source: &'run InputSource<'run>) -> Self {
		let encoder_map: BTreeMap<PathBuf, FolderEncoder> = source
			.workspace
			.package_list
			.iter()
			.map(|package| (package.directory.clone(), FolderEncoder::new()))
			.collect();
		Self {
			built_set: source
				.compiled_set
				.iter()
				.filter_map(|path| owner_list(path, &encoder_map).into_iter().next())
				.collect(),
			encoder_map,
			document_list: Vec::new(),
			path_list: Vec::new(),
			shared: KeyEncoder::new(DOMAIN, VERSION),
			source,
		}
	}
}

impl InputSource<'_> {
	fn is_top(&self, folder: &Path) -> bool {
		folder == self.root || folder == self.workspace.root
	}
}

fn is_code_place(path: &Path, folder: &Path) -> bool {
	path.strip_prefix(folder).is_ok_and(|inside| {
		inside == Path::new(BUILD_SCRIPT) || (inside.starts_with(SOURCE_FOLDER) && is_rust(inside))
	})
}

fn is_rust(path: &Path) -> bool {
	path.extension() == Some(OsStr::new("rs"))
}

const fn kind_number(kind: EntryKind) -> usize {
	match kind {
		EntryKind::Executable => 0,
		EntryKind::File => 1,
		EntryKind::Submodule => 2,
		EntryKind::Symlink => 3,
	}
}

fn owner_list(path: &Path, encoder_map: &BTreeMap<PathBuf, FolderEncoder>) -> Vec<PathBuf> {
	path.ancestors()
		.skip(1)
		.filter(|folder| encoder_map.contains_key(*folder))
		.map(Path::to_path_buf)
		.collect()
}
