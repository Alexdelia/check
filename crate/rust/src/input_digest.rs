use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use once::{Key, KeyEncoder};
use tree::{Entry, EntryKind};

use crate::TestRequest;
use crate::workspace::{Package, Workspace};

const BUILD_SCRIPT: &str = "build.rs";
const DOMAIN: &str = "check-rust-input";
const SOURCE_FOLDER: &str = "src";
const VERSION: u32 = 1;

#[derive(Debug)]
pub(crate) struct InputDigest {
	digest_map: BTreeMap<PathBuf, FolderDigest>,
	shared: Key,
}

#[derive(Debug)]
struct FolderDigest {
	data: Key,
	own: Key,
}

#[derive(Debug)]
struct FolderEncoder {
	data: KeyEncoder,
	own: KeyEncoder,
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

impl InputDigest {
	pub(crate) fn key(&self, workspace: &Workspace, package: &Package) -> Key {
		let mut encoder = KeyEncoder::new(DOMAIN, VERSION);
		encoder.push_key(&self.shared);
		if let Some(digest) = self.digest_map.get(&package.directory) {
			encoder.push_key(&digest.own);
		}
		for dependency in workspace.dependency_closure(package) {
			if let Some(digest) = self.digest_map.get(&dependency.directory) {
				encoder.push_text(&dependency.name);
				encoder.push_key(&digest.data);
			}
		}
		encoder.key()
	}

	pub(crate) fn read(request: &TestRequest<'_>, workspace: &Workspace) -> Self {
		let mut shared = KeyEncoder::new(DOMAIN, VERSION);
		let mut encoder_map: BTreeMap<PathBuf, FolderEncoder> = workspace
			.package_list
			.iter()
			.map(|package| (package.directory.clone(), FolderEncoder::new()))
			.collect();
		for (path, entry) in request.tree.iter() {
			if !(request.input)(path) {
				continue;
			}
			let absolute = request.root.join(path);
			let owner = absolute
				.ancestors()
				.skip(1)
				.find(|folder| encoder_map.contains_key(*folder));
			let is_shared = owner.is_none_or(|folder| folder == request.root);
			let is_code = owner.is_some_and(|folder| is_compiled(&absolute, folder));
			if is_shared && !is_code {
				push(&mut shared, path, entry);
			}
			if let Some(encoder) = owner.and_then(|folder| encoder_map.get_mut(folder)) {
				if !is_code {
					push(&mut encoder.own, path, entry);
				}
				if !is_rust(path) {
					push(&mut encoder.data, path, entry);
				}
			}
		}
		Self {
			digest_map: encoder_map
				.into_iter()
				.map(|(folder, encoder)| (folder, encoder.finish()))
				.collect(),
			shared: shared.key(),
		}
	}
}

const fn kind_number(kind: EntryKind) -> usize {
	match kind {
		EntryKind::Executable => 0,
		EntryKind::File => 1,
		EntryKind::Submodule => 2,
		EntryKind::Symlink => 3,
	}
}

fn is_compiled(path: &Path, folder: &Path) -> bool {
	path.strip_prefix(folder).is_ok_and(|inside| {
		inside == Path::new(BUILD_SCRIPT) || (inside.starts_with(SOURCE_FOLDER) && is_rust(inside))
	})
}

fn is_rust(path: &Path) -> bool {
	path.extension() == Some(OsStr::new("rs"))
}

fn push(encoder: &mut KeyEncoder, path: &Path, entry: &Entry) {
	encoder.push_byte_list(path.as_os_str().as_bytes());
	encoder.push_count(kind_number(entry.kind));
	encoder.push_byte_list(entry.id.as_bytes());
}
