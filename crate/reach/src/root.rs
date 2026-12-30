use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;
use std::sync::Arc;

use object::{AtomTable, Binding, Digest, Encoder, PartRole, is_mangled, screen_path};
use once::{Key, KeyEncoder};

use crate::atom_graph::AtomGraph;
use crate::fold::Fold;
use crate::key::VERSION;
use crate::{Link, LinkInput, Undecided};

const EDGE_PREFIX_LIST: [&[u8]; 2] = [b"__start_", b"__stop_"];
const FILE_OPTION_LIST: [&[u8]; 2] = [b"--dynamic-list=", b"--version-script="];
const MAIN: &[u8] = b"main";
const MOVED_MARK: &[u8] = b".llvm.";
const SHIM_CRATE: &[u8] = b"7___rustc";
const SHIM_PATH: &str = "__rustc::";

pub(crate) fn root_key(
	link: &Link,
	graph: &AtomGraph<'_>,
	fold: &mut Fold<'_, '_>,
) -> Result<Key, Undecided> {
	let mut encoder = KeyEncoder::new("check-reach-root", VERSION);
	push_link(&mut encoder, link)?;
	push_part_list(&mut encoder, graph, fold)?;
	push_global_list(&mut encoder, graph, fold)?;
	Ok(encoder.key())
}

fn argument_text(argument: &[u8], link: &Link) -> Vec<u8> {
	FILE_OPTION_LIST
		.iter()
		.find_map(|option| {
			let path = Path::new(OsStr::from_bytes(argument.strip_prefix(*option)?));
			let content = link
				.library_map
				.get(path)
				.map_or_else(String::new, ToString::to_string);
			Some([option, file_name(path), content.as_bytes()].concat())
		})
		.unwrap_or_else(|| argument.to_vec())
}

fn file_name(path: &Path) -> &[u8] {
	path.file_name().map_or(&[], OsStr::as_bytes)
}

fn is_root_name(name: &[u8]) -> bool {
	if name == MAIN {
		return false;
	}
	!is_mangled(name)
		&& !name
			.windows(MOVED_MARK.len())
			.any(|part| part == MOVED_MARK)
		|| name
			.windows(SHIM_CRATE.len())
			.any(|part| part == SHIM_CRATE)
			&& screen_path(name).is_some_and(|path| path.starts_with(SHIM_PATH))
}

fn push_global_list(
	encoder: &mut KeyEncoder,
	graph: &AtomGraph<'_>,
	fold: &mut Fold<'_, '_>,
) -> Result<(), Undecided> {
	let mut found = Vec::new();
	for (at, table) in graph.table_list().iter().enumerate() {
		for definition in &table.definition_list {
			if definition.binding == Binding::Local || !is_root_name(table.text(definition.name)) {
				continue;
			}
			let node = graph.node(at, definition.atom).ok_or(Undecided::TooLarge)?;
			let mut own = Encoder::default();
			own.push_tag(u8::from(definition.binding == Binding::Weak));
			own.push_tag(u8::from(definition.is_indirect));
			own.push_number(definition.offset);
			own.push_digest(fold.reach(node)?);
			found.push((
				table.name(definition.name).unwrap_or_default(),
				own.digest(),
			));
		}
	}
	found.sort_by_key(|(name, _)| *name);
	found.dedup();
	encoder.push_count(found.len());
	for (name, own) in found {
		push_digest(encoder, name);
		push_digest(encoder, own);
	}
	Ok(())
}

fn push_digest(encoder: &mut KeyEncoder, digest: Digest) {
	encoder.push_byte_list(&digest.to_byte_array());
}

fn push_link(encoder: &mut KeyEncoder, link: &Link) -> Result<(), Undecided> {
	encoder.push_count(link.argument_list.len());
	for argument in &link.argument_list {
		encoder.push_byte_list(&argument_text(argument.as_bytes(), link));
	}
	for input in &link.input_list {
		match input {
			LinkInput::Archive(_) | LinkInput::Object(_) => {}
			LinkInput::Shared(path) => {
				encoder.push_byte_list(file_name(path));
				let content = link
					.library_map
					.get(path)
					.ok_or_else(|| Undecided::UnknownLibrary(path.display().to_string()))?;
				encoder.push_key(content);
			}
			LinkInput::Toolchain(path) => encoder.push_byte_list(file_name(path)),
		}
	}
	Ok(())
}

fn push_part_list(
	encoder: &mut KeyEncoder,
	graph: &AtomGraph<'_>,
	fold: &mut Fold<'_, '_>,
) -> Result<(), Undecided> {
	let read_set = read_section_set(graph.table_list());
	for (at, table) in graph.table_list().iter().enumerate() {
		for part in &table.part_list {
			let section = table.name(part.section).unwrap_or_default();
			if part.role == PartRole::Listed && !read_set.contains(&section) {
				continue;
			}
			let node = graph.node(at, part.atom).ok_or(Undecided::TooLarge)?;
			push_digest(encoder, section);
			push_digest(encoder, fold.reach(node)?);
		}
	}
	Ok(())
}

fn read_section_set(table_list: &[Arc<AtomTable>]) -> BTreeSet<Digest> {
	let mut wanted_list = Vec::new();
	for table in table_list {
		for part in &table.part_list {
			if part.role == PartRole::Listed {
				let section = table.text(part.section);
				for prefix in EDGE_PREFIX_LIST {
					wanted_list
						.push((Digest::of(&[prefix, section].concat()), Digest::of(section)));
				}
			}
		}
	}
	wanted_list.sort_unstable();
	wanted_list.dedup();
	if wanted_list.is_empty() {
		return BTreeSet::new();
	}
	table_list
		.iter()
		.flat_map(|table| &table.name_list)
		.filter_map(|name| {
			let place = wanted_list.partition_point(|(edge, _)| edge < name);
			wanted_list
				.get(place)
				.filter(|(edge, _)| edge == name)
				.map(|(_, section)| *section)
		})
		.collect()
}
