use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

use tempfile::TempDir;

use crate::private_tree::PrivateTree;
use crate::stored_tree::private_index;
use crate::{Git, GitError, ObjectId, StagedFile};

pub(crate) fn checkout_form(
	git: &Git<'_>,
	index_file: Option<&Path>,
	file_list: &[StagedFile],
) -> Result<Vec<Vec<u8>>, GitError> {
	if file_list.is_empty() {
		return Ok(Vec::new());
	}
	let scratch = TempDir::new().map_err(|error| GitError::file(git.directory(), error))?;
	let index = private_index(git, index_file, scratch.path())?;
	let private = PrivateTree::new(git, file_list)?;
	private.stage(Some(&index))?;
	private.remove()?;
	drop(private.answer(
		&["checkout-index", "--force", "-z", "--stdin"],
		Some(&index),
		private.name_input(),
	)?);
	private.read()
}

pub(crate) fn clean_id_list(
	git: &Git<'_>,
	file_list: &[StagedFile],
) -> Result<Vec<ObjectId>, GitError> {
	if file_list.is_empty() {
		return Ok(Vec::new());
	}
	let private = PrivateTree::new(git, file_list)?;
	let input = file_list
		.iter()
		.flat_map(|file| quoted(&file.path))
		.collect();
	let argument_list = ["hash-object", "--stdin-paths"];
	let output = private.answer(&argument_list, None, input)?.stdout;
	let id_list: Option<Vec<ObjectId>> = output
		.split(|byte| *byte == b'\n')
		.filter(|line| !line.is_empty())
		.map(ObjectId::parse)
		.collect();
	id_list
		.filter(|found| found.len() == file_list.len())
		.ok_or_else(|| GitError::output(&git.steady_call(&argument_list)))
}

fn quoted(path: &Path) -> Vec<u8> {
	let mut line = vec![b'"'];
	for byte in path.as_os_str().as_bytes() {
		match byte {
			b'\n' => line.extend_from_slice(b"\\n"),
			b'\r' => line.extend_from_slice(b"\\r"),
			b'"' | b'\\' => line.extend_from_slice(&[b'\\', *byte]),
			_ => line.push(*byte),
		}
	}
	line.extend_from_slice(b"\"\n");
	line
}
