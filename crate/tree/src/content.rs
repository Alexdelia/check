use std::io::{self, ErrorKind};
use std::path::Path;

use crate::disk;
use crate::git_error::printable;
use crate::record::split_once;
use crate::{Entry, EntryKind, Git, ObjectId, Tree, parallel};

#[derive(Clone, Debug)]
pub struct Content<'content> {
	disk: Option<(&'content Path, &'content Tree)>,
	git: Option<&'content Git<'content>>,
}

impl<'content> Content<'content> {
	#[must_use]
	pub const fn new(
		git: Option<&'content Git<'content>>,
		disk: Option<(&'content Path, &'content Tree)>,
	) -> Self {
		Self { disk, git }
	}

	fn on_disk(&self, path: &Path, entry: &Entry) -> Option<Vec<u8>> {
		let (root, tree) = self.disk?;
		if tree.get(path)?.id != entry.id {
			return None;
		}
		let byte_list = disk::read(root, path).ok()?.into_content()?;
		(ObjectId::of_blob(entry.id.format(), &byte_list) == entry.id).then_some(byte_list)
	}

	pub fn read(&self, path: &Path, entry: &Entry) -> io::Result<Vec<u8>> {
		self.read_list(&[(path, entry)])
			.pop()
			.unwrap_or_else(|| Err(unavailable(path, entry)))
	}

	pub fn read_each<Kept, Keep>(
		&self,
		file_list: &[(&Path, &Entry)],
		keep: Keep,
	) -> Vec<io::Result<Kept>>
	where
		Kept: Send,
		Keep: Fn(Vec<u8>) -> Kept + Sync,
	{
		let found_list = parallel::map(file_list, |located| {
			let (path, entry) = *located;
			if entry.kind == EntryKind::Submodule {
				Some(keep(Vec::new()))
			} else {
				self.on_disk(path, entry).map(&keep)
			}
		});
		let missing_list: Vec<ObjectId> = found_list
			.iter()
			.zip(file_list)
			.filter(|pair| pair.0.is_none())
			.map(|pair| pair.1.1.id)
			.collect();
		let mut stored_list = self.stored_list(&missing_list).into_iter();
		found_list
			.into_iter()
			.zip(file_list)
			.map(|(found, located)| {
				if let Some(byte_list) = found {
					return Ok(byte_list);
				}
				let stored = stored_list.next().unwrap_or(Ok(None))?;
				stored
					.map(&keep)
					.ok_or_else(|| unavailable(located.0, located.1))
			})
			.collect()
	}

	#[must_use]
	pub fn read_list(&self, file_list: &[(&Path, &Entry)]) -> Vec<io::Result<Vec<u8>>> {
		self.read_each(file_list, |content| content)
	}

	fn stored_list(&self, id_list: &[ObjectId]) -> Vec<io::Result<Option<Vec<u8>>>> {
		let Some(git) = self.git.filter(|_| !id_list.is_empty()) else {
			return Vec::new();
		};
		let input: Vec<String> = id_list.iter().map(ToString::to_string).collect();
		let call = git
			.steady_call(&["cat-file", "--batch"])
			.with_stdin(format!("{line_list}\n", line_list = input.join("\n")));
		match git.passed(&call) {
			Ok(captured) => {
				let mut output = captured.stdout.as_slice();
				id_list.iter().map(|_| Ok(next_blob(&mut output))).collect()
			}
			Err(error) => id_list
				.iter()
				.map(|_| Err(io::Error::other(error.to_string())))
				.collect(),
		}
	}
}

pub(crate) fn next_blob(output: &mut &[u8]) -> Option<Vec<u8>> {
	let (header, rest) = split_once(output, b'\n')?;
	*output = rest;
	let mut field_list = header.split(|byte| *byte == b' ').skip(1);
	let kind = field_list.next()?;
	let size: usize = str::from_utf8(field_list.next()?).ok()?.parse().ok()?;
	let (content, after) = rest.split_at_checked(size)?;
	*output = after.strip_prefix(b"\n")?;
	(kind == b"blob").then(|| content.to_vec())
}

fn unavailable(path: &Path, entry: &Entry) -> io::Error {
	io::Error::new(
		ErrorKind::NotFound,
		format!(
			"content `{id}` of `{path}` is neither on disk nor in git",
			id = entry.id,
			path = printable(path)
		),
	)
}
