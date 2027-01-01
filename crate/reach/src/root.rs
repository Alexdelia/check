use std::collections::BTreeSet;
use std::sync::Arc;

use object::{AtomTable, Binding, Digest, Encoder, Part, PartRole, is_mangled, screen_path};
use once::{Key, KeyEncoder};

use crate::atom_graph::AtomGraph;
use crate::doubt::push_doubt;
use crate::fold::Fold;
use crate::key::VERSION;
use crate::link_order::push_link;
use crate::link_walk::LINKER_LIST;
use crate::live::live_list;
use crate::number::index;
use crate::start_name::MAIN;
use crate::{Link, Undecided};

const EDGE_PREFIX_LIST: [&[u8]; 2] = [b"__start_", b"__stop_"];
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
	push_doubt(&mut encoder, link, graph);
	Ok(encoder.key())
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
			own.push_tag(graph.way(node));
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

fn push_order(encoder: &mut KeyEncoder, graph: &AtomGraph<'_>, place_list: &[(Digest, u32)]) {
	for linker in LINKER_LIST {
		let mut found: Vec<(Digest, usize, usize)> = place_list
			.iter()
			.enumerate()
			.filter_map(|(position, (section, node))| {
				Some((*section, graph.rank(linker, *node)?, position))
			})
			.collect();
		found.sort_unstable();
		encoder.push_count(found.len());
		for (_, _, position) in found {
			encoder.push_count(position);
		}
	}
}

fn push_part_list(
	encoder: &mut KeyEncoder,
	graph: &AtomGraph<'_>,
	fold: &mut Fold<'_, '_>,
) -> Result<(), Undecided> {
	let read_set = read_section_set(graph.table_list());
	let is_read =
		|part: &Part, section: &Digest| part.role == PartRole::Start || read_set.contains(section);
	let mut live = None;
	let mut place_list = Vec::new();
	for (at, table) in graph.table_list().iter().enumerate() {
		for part in &table.part_list {
			let section = table.name(part.section).unwrap_or_default();
			if !is_read(part, &section) {
				continue;
			}
			let node = graph.node(at, part.atom).ok_or(Undecided::TooLarge)?;
			push_digest(encoder, section);
			push_digest(encoder, state(part, node, graph, &mut live));
			push_digest(encoder, fold.reach(node)?);
			place_list.push((section, node));
		}
	}
	push_order(encoder, graph, &place_list);
	Ok(())
}

fn read_section_set(table_list: &[Arc<AtomTable>]) -> BTreeSet<Digest> {
	let mut wanted_list = Vec::new();
	for table in table_list {
		for part in &table.part_list {
			if part.role != PartRole::Start {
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

fn state(
	part: &Part,
	node: u32,
	graph: &AtomGraph<'_>,
	live: &mut Option<[Vec<bool>; 2]>,
) -> Digest {
	let mut encoder = Encoder::default();
	encoder.push_tag(graph.way(node));
	if part.role == PartRole::Loose {
		let linked_live =
			live.get_or_insert_with(|| LINKER_LIST.map(|linker| live_list(graph, linker)));
		for list in linked_live {
			encoder.push_tag(u8::from(list.get(index(node)) == Some(&true)));
		}
	}
	encoder.digest()
}
