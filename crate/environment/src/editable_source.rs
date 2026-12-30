use std::ffi::{OsStr, OsString};
use std::fs;
use std::os::unix::ffi::{OsStrExt as _, OsStringExt as _};
use std::path::{Path, PathBuf};

use crate::python_package::{name_list, package_folder_list};

const CODE_START: &[u8] = b"import";
const DIRECT_FILE: &str = "direct_url.json";
const EDITABLE_MARK: &[u8] = b"\"editable\":true";
const ESCAPE: u8 = b'%';
const LINK_KIND: &str = "pth";
const LINE_END: u8 = b'\n';
const NAME_END: char = '-';
const PACKAGE_KIND: &str = "dist-info";
const PLACE_START: &[u8] = b"file://";
const SOURCE_KIND: &str = "py";

#[derive(Clone, Copy)]
pub(crate) struct EditableSource<'source> {
	pub environment: &'source Path,
	pub worktree: &'source Path,
}

impl EditableSource<'_> {
	pub(crate) fn find_list(&self, library: &Path) -> Vec<PathBuf> {
		let path_list: Vec<PathBuf> = package_folder_list(library)
			.iter()
			.flat_map(|folder| name_list(folder).into_iter().map(|name| folder.join(name)))
			.collect();
		let written_list: Vec<(String, Vec<PathBuf>)> = path_list
			.iter()
			.map(|path| (plain_name(&file_name(path)), self.written_list(path)))
			.filter(|(_, source_list)| !source_list.is_empty())
			.collect();
		let origin_list = path_list.iter().filter_map(|path| {
			let origin = self.origin(path)?;
			let package = package_name(path);
			let is_written = written_list.iter().any(|(name, source_list)| {
				name.contains(&package)
					&& source_list.iter().any(|source| source.starts_with(&origin))
			});
			(!is_written).then_some(origin)
		});
		let mut source_list: Vec<PathBuf> = written_list
			.iter()
			.flat_map(|(_, source_list)| source_list.iter().cloned())
			.chain(origin_list)
			.collect();
		source_list.sort_unstable();
		source_list.dedup();
		source_list
	}

	fn inside(&self, path: &Path) -> Option<PathBuf> {
		let real = fs::canonicalize(path).ok()?;
		if fs::canonicalize(self.environment).is_ok_and(|folder| real.starts_with(folder)) {
			return None;
		}
		real.strip_prefix(self.worktree).ok().map(Path::to_path_buf)
	}

	fn linked_list(&self, path: &Path, text: &[u8]) -> Vec<PathBuf> {
		let folder = path.parent().unwrap_or(path);
		text.split(|byte| *byte == LINE_END)
			.map(<[u8]>::trim_ascii)
			.filter(|line| !line.is_empty())
			.flat_map(|line| {
				if line.starts_with(CODE_START) {
					self.quoted_list(line)
				} else {
					self.inside(&folder.join(OsStr::from_bytes(line)))
						.into_iter()
						.collect()
				}
			})
			.collect()
	}

	fn origin(&self, path: &Path) -> Option<PathBuf> {
		if path.extension()? != PACKAGE_KIND {
			return None;
		}
		let text = fs::read(path.join(DIRECT_FILE)).ok()?;
		let tight: Vec<u8> = text
			.iter()
			.copied()
			.filter(|byte| !byte.is_ascii_whitespace())
			.collect();
		if !holds(&tight, EDITABLE_MARK) {
			return None;
		}
		let place = text
			.split(|byte| *byte == b'"')
			.find_map(|word| word.strip_prefix(PLACE_START))?;
		self.inside(Path::new(&OsString::from_vec(decoded(place))))
	}

	fn quoted_list(&self, text: &[u8]) -> Vec<PathBuf> {
		let root = self.worktree.as_os_str().as_bytes();
		text.split(|byte| matches!(*byte, b'"' | b'\'' | LINE_END))
			.filter_map(|word| word.strip_prefix(root))
			.filter(|rest| rest.is_empty() || rest.starts_with(b"/"))
			.map(|rest| Path::new(OsStr::from_bytes(rest.strip_prefix(b"/").unwrap_or(rest))))
			.filter(|inside| !self.worktree.join(inside).starts_with(self.environment))
			.map(Path::to_path_buf)
			.collect()
	}

	fn written_list(&self, path: &Path) -> Vec<PathBuf> {
		let Some(kind) = path.extension() else {
			return Vec::new();
		};
		if kind == LINK_KIND {
			self.linked_list(path, &fs::read(path).unwrap_or_default())
		} else if kind == SOURCE_KIND {
			self.quoted_list(&fs::read(path).unwrap_or_default())
		} else {
			Vec::new()
		}
	}
}

fn decoded(text: &[u8]) -> Vec<u8> {
	let mut piece_list = text.split(|byte| *byte == ESCAPE);
	let mut plain = piece_list.next().unwrap_or_default().to_vec();
	for piece in piece_list {
		let escaped = piece
			.split_at_checked(2)
			.and_then(|(code, rest)| Some((str::from_utf8(code).ok()?, rest)))
			.and_then(|(code, rest)| Some((u8::from_str_radix(code, 16).ok()?, rest)));
		if let Some((byte, rest)) = escaped {
			plain.push(byte);
			plain.extend(rest);
		} else {
			plain.push(ESCAPE);
			plain.extend(piece);
		}
	}
	plain
}

fn file_name(path: &Path) -> String {
	path.file_name()
		.unwrap_or_default()
		.to_string_lossy()
		.into_owned()
}

fn holds(text: &[u8], wanted: &[u8]) -> bool {
	text.windows(wanted.len()).any(|window| window == wanted)
}

fn package_name(path: &Path) -> String {
	let name = file_name(path);
	plain_name(
		name.split_once(NAME_END)
			.map_or(&name, |(package, _)| package),
	)
}

fn plain_name(name: &str) -> String {
	name.to_lowercase().replace([NAME_END, '.'], "_")
}
