use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::spelling::path_spelling_list;
use crate::store_path::STORE;

const PLACE_KEYWORD: &str = "at ";
const REFERENCE_END: char = '\u{bb}';
const REFERENCE_START: char = '\u{ab}';

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ShellPlace {
	pub column: Option<u32>,
	pub line: u32,
	pub path: PathBuf,
}

pub(crate) fn innermost_place(error_text: &str, root: &Path) -> Option<ShellPlace> {
	let root_list = path_spelling_list(root);
	error_text.lines().rev().find_map(|line| {
		let (source, line_number, column) = named_position(line)?;
		(line_number > 0).then_some(ShellPlace {
			column,
			line: line_number,
			path: project_path(source, &root_list)?,
		})
	})
}

fn in_reference(source: &str, root_list: &[PathBuf]) -> Option<PathBuf> {
	let (reference, path) = source
		.strip_prefix(REFERENCE_START)?
		.split_once(REFERENCE_END)?;
	let folder = reference.split('?').next()?;
	let start = folder.find('/')?;
	let absolute = folder.get(start..)?.trim_start_matches("//");
	root_list
		.iter()
		.any(|root| Path::new(absolute) == root)
		.then(|| PathBuf::from(path.trim_start_matches('/')))
}

fn in_root(source: &str, root_list: &[PathBuf]) -> Option<PathBuf> {
	root_list
		.iter()
		.find_map(|root| Path::new(source).strip_prefix(root).ok())
		.map(Path::to_path_buf)
}

fn in_store_copy(source: &str, root_list: &[PathBuf]) -> Option<PathBuf> {
	let inside = Path::new(source).strip_prefix(STORE).ok()?;
	let path: PathBuf = inside.components().skip(1).collect();
	let own = fs::read(root_list.first()?.join(&path)).ok()?;
	fs::read(source)
		.map_or(true, |copy| copy == own)
		.then_some(path)
}

pub(crate) fn named_position(line: &str) -> Option<(&str, u32, Option<u32>)> {
	position(line.trim().strip_prefix(PLACE_KEYWORD)?)
}

fn position(text: &str) -> Option<(&str, u32, Option<u32>)> {
	let (before, last) = split_number(text.trim_end_matches(':'))?;
	Some(match split_number(before) {
		Some((source, line)) => (source, line, Some(last)),
		None => (before, last, None),
	})
}

fn project_path(source: &str, root_list: &[PathBuf]) -> Option<PathBuf> {
	in_root(source, root_list)
		.or_else(|| in_store_copy(source, root_list))
		.or_else(|| in_reference(source, root_list))
		.filter(|path| !path.as_os_str().is_empty())
}

fn split_number(text: &str) -> Option<(&str, u32)> {
	let (before, digits) = text.rsplit_once(':')?;
	Some((before, digits.parse().ok()?))
}
