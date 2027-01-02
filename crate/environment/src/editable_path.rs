use std::ffi::OsStr;
use std::fs;
use std::io;
use std::iter;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use crate::python_package::{name_list, package_folder_list};

const CODE_START: &[u8] = b"import";
const LINE_END: u8 = b'\n';
const LINK_KIND: &str = "pth";
const PATH_SEPARATOR: u8 = b'/';
const SOURCE_KIND: &str = "py";

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct EditablePath {
	pub copied_list: Vec<(PathBuf, PathBuf)>,
	pub path_list: Vec<PathBuf>,
}

pub(crate) struct EditableSearch<'search> {
	pub copy_folder: &'search Path,
	pub snapshot: &'search Path,
	pub worktree: &'search Path,
}

impl EditableSearch<'_> {
	fn copied(&self, source: &Path, place: &Path) -> io::Result<bool> {
		let text = fs::read(source)?;
		let moved = self.root_list().iter().fold(text.clone(), |known, root| {
			replaced(
				&known,
				root.as_os_str().as_bytes(),
				self.snapshot.as_os_str().as_bytes(),
			)
		});
		if moved == text {
			return Ok(false);
		}
		if let Some(folder) = place.parent() {
			fs::create_dir_all(folder)?;
		}
		fs::write(place, moved).map(|()| true)
	}

	pub(crate) fn find(&self, library: &Path, environment: &Path) -> io::Result<EditablePath> {
		let mut found = EditablePath::default();
		for folder in package_folder_list(library) {
			for name in name_list(&folder) {
				let path = folder.join(&name);
				let Some(kind) = path.extension() else {
					continue;
				};
				if kind == LINK_KIND {
					found.path_list.extend(self.moved_line_list(
						&fs::read(&path)?,
						&folder,
						environment,
					));
				}
				if kind == SOURCE_KIND && path.is_file() {
					let place = self.copy_folder.join(&name);
					if !place.exists() && self.copied(&path, &place)? {
						found.copied_list.push((place, path));
					}
				}
			}
		}
		Ok(found)
	}

	fn moved_line(&self, line: &[u8], folder: &Path, environment: &Path) -> Option<PathBuf> {
		let given = folder.join(OsStr::from_bytes(line));
		let real = fs::canonicalize(&given).unwrap_or(given);
		let is_installed = iter::once(environment.to_path_buf())
			.chain(fs::canonicalize(environment).ok())
			.any(|own| real.starts_with(own));
		if is_installed {
			return None;
		}
		self.root_list().iter().find_map(|root| {
			let inside = real.strip_prefix(root).ok()?;
			Some(if inside.as_os_str().is_empty() {
				self.snapshot.to_path_buf()
			} else {
				self.snapshot.join(inside)
			})
		})
	}

	fn moved_line_list(&self, text: &[u8], folder: &Path, environment: &Path) -> Vec<PathBuf> {
		text.split(|byte| *byte == LINE_END)
			.map(<[u8]>::trim_ascii)
			.filter(|line| !line.is_empty() && !line.starts_with(CODE_START))
			.filter_map(|line| self.moved_line(line, folder, environment))
			.collect()
	}

	fn root_list(&self) -> Vec<PathBuf> {
		let mut root_list = vec![self.worktree.to_path_buf()];
		root_list.extend(
			fs::canonicalize(self.worktree)
				.ok()
				.filter(|real| real != self.worktree),
		);
		root_list
	}
}

const fn is_name(byte: u8) -> bool {
	byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_') || !byte.is_ascii()
}

fn replaced(text: &[u8], from: &[u8], to: &[u8]) -> Vec<u8> {
	let mut moved = Vec::with_capacity(text.len());
	let mut rest = text;
	while let Some((first, after)) = rest.split_first() {
		let end = rest
			.strip_prefix(from)
			.filter(|left| left.first().is_none_or(|next| !is_name(*next)))
			.filter(|_| moved.last().is_none_or(|last| *last != PATH_SEPARATOR));
		if let Some(left) = end {
			moved.extend_from_slice(to);
			rest = left;
		} else {
			moved.push(*first);
			rest = after;
		}
	}
	moved
}
