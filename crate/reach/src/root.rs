use std::collections::BTreeMap;

use object::{Binding, Digest, LinkedProgram, is_mangled, screen_path};
use once::{Key, KeyEncoder};

use crate::atom_graph::AtomGraph;
use crate::c_library::{counts_as_a_whole, needed_digest};
use crate::fold::Fold;
use crate::group::shaped;
use crate::held_name::Holding;
use crate::key::VERSION;
use crate::link_option::push_link;
use crate::listed_order::push_listed;
use crate::name_origin::NameOrigin;
use crate::start_name::MAIN;
use crate::start_order::push_start;
use crate::table_print::TablePrint;
use crate::unread_library::no_unread_library;
use crate::{Link, Undecided};

const MOVED_MARK: &[u8] = b".llvm.";
const OLD_SHIM_PREFIX: &[u8] = b"__rust_";
const SHIM_CRATE: &[u8] = b"7___rustc";
const SHIM_PATH: &str = "__rustc::";

struct RootName<'table> {
	is_shim: bool,
	print_list: Vec<Option<TablePrint<'table>>>,
	reach_list: Vec<Digest>,
	text: &'table [u8],
}

pub(crate) fn root_key(
	link: &Link,
	program: &LinkedProgram<'_>,
	graph: &AtomGraph<'_>,
	fold: &mut Fold<'_, '_>,
) -> Result<Key, Undecided> {
	let origin = NameOrigin::new(link, program, graph.held());
	no_unread_library(link, program, graph, &origin)?;
	let mut encoder = KeyEncoder::new("check-reach-root", VERSION);
	push_link(&mut encoder, link)?;
	if counts_as_a_whole(program, graph) {
		push_digest(&mut encoder, needed_digest(program));
	}
	encoder.push_count(program.folder_list.len());
	for folder in &program.folder_list {
		encoder.push_byte_list(folder);
	}
	encoder.push_count(program.adopted_list.len());
	for name in &program.adopted_list {
		encoder.push_byte_list(name);
	}
	push_start(&mut encoder, program, graph, fold, &origin)?;
	push_listed(&mut encoder, program, graph, fold)?;
	push_name_list(&mut encoder, graph, fold, &origin)?;
	Ok(encoder.key())
}

fn is_shim(name: &[u8]) -> bool {
	name.starts_with(OLD_SHIM_PREFIX)
		|| name
			.windows(SHIM_CRATE.len())
			.any(|part| part == SHIM_CRATE)
			&& screen_path(name).is_some_and(|path| path.starts_with(SHIM_PATH))
}

fn is_free_name(name: &[u8]) -> bool {
	name != MAIN
		&& !is_mangled(name)
		&& !name
			.windows(MOVED_MARK.len())
			.any(|part| part == MOVED_MARK)
}

fn is_unknown(
	graph: &AtomGraph<'_>,
	origin: &NameOrigin<'_>,
	name: Digest,
	found: &RootName<'_>,
) -> bool {
	origin.is_open()
		&& found.print_list.iter().all(Option::is_some)
		&& !origin.is_shared(found.text)
		&& origin.is_unknown(graph.held().place_list(name))
}

pub(crate) fn push_digest(encoder: &mut KeyEncoder, digest: Digest) {
	encoder.push_byte_list(&digest.to_byte_array());
}

fn push_name_list(
	encoder: &mut KeyEncoder,
	graph: &AtomGraph<'_>,
	fold: &mut Fold<'_, '_>,
	origin: &NameOrigin<'_>,
) -> Result<(), Undecided> {
	for (name, found) in root_name_map(graph, fold)? {
		let mut holding = graph.held().holding(name, &found.print_list);
		if holding == Holding::Foreign && is_unknown(graph, origin, name, &found) {
			return Err(origin.undecided(found.text));
		}
		if found.is_shim {
			holding = Holding::Foreign;
		}
		let mut told_list = match holding {
			Holding::Absent => continue,
			Holding::Foreign => found.reach_list,
			Holding::Held(position_list) => {
				encoder.push_text("held");
				position_list
					.iter()
					.filter_map(|position| found.reach_list.get(*position).copied())
					.collect()
			}
			Holding::Unknown if graph.held().has_name_table() => found.reach_list,
			Holding::Unknown => return Err(Undecided::NoNameTable),
		};
		told_list.sort_unstable();
		told_list.dedup();
		if told_list.len() > 1 && !found.is_shim {
			return Err(Undecided::Ambiguous(
				String::from_utf8_lossy(found.text).into_owned(),
			));
		}
		let count = graph.held().place_count(name);
		push_digest(encoder, name);
		encoder.push_count(count.local);
		encoder.push_count(count.shared);
		encoder.push_count(told_list.len());
		for reach in told_list {
			push_digest(encoder, reach);
		}
	}
	Ok(())
}

fn root_name_map<'table>(
	graph: &AtomGraph<'table>,
	fold: &mut Fold<'_, '_>,
) -> Result<BTreeMap<Digest, RootName<'table>>, Undecided> {
	let mut found: BTreeMap<Digest, RootName<'_>> = BTreeMap::new();
	for (at, table) in graph.table_list().iter().enumerate() {
		for definition in &table.definition_list {
			let text = table.text(definition.name);
			let is_shim = is_shim(text);
			if definition.binding == Binding::Local || !is_shim && !is_free_name(text) {
				continue;
			}
			let node = graph.node(at, definition.atom).ok_or(Undecided::TooLarge)?;
			let reach = shaped(
				(definition.offset, definition.is_indirect),
				fold.reach(node)?,
			);
			let known = found
				.entry(table.name(definition.name).unwrap_or_default())
				.or_insert_with(|| RootName {
					is_shim,
					print_list: Vec::new(),
					reach_list: Vec::new(),
					text,
				});
			known
				.print_list
				.push(TablePrint::new(table, definition.print));
			known.reach_list.push(reach);
		}
	}
	Ok(found)
}
