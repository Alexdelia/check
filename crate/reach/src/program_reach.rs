use std::collections::BTreeMap;
use std::sync::Arc;

use object::{AtomTable, Digest, Encoder, LinkedProgram};
use once::{Key, KeyEncoder};

use crate::atom_graph::{AtomGraph, Edge};
use crate::change::{explain, mark_list};
use crate::fold::Fold;
use crate::harness::{Descriptor, Harness, harness_list};
use crate::held_name::Holding;
use crate::key::{VERSION, key};
use crate::label::{LabelMap, label_digest};
use crate::number::index;
use crate::root::root_key;
use crate::start_name::{MAIN, START};
use crate::{EarlierProgram, FlagMap, Link, Undecided};

const ENTRY_DOMAIN: &str = "check-reach-entry";
const LABEL_SEPARATOR: &str = ", ";
const REACH_DOMAIN: &str = "check-reach";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Entry {
	pub hash: Key,
	pub label: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProgramReach {
	pub earlier: Option<Key>,
	pub entry_list: Vec<Entry>,
	pub main: Key,
	pub root: Key,
	pub test_map: BTreeMap<String, TestReach>,
	pub whole: Key,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TestReach {
	pub cause: Option<String>,
	pub descriptor: Key,
	pub reach: Key,
}

#[derive(Debug)]
pub struct ReachGraph<'table> {
	graph: AtomGraph<'table>,
	harness_list: Vec<Harness>,
	link: &'table Link,
	program: &'table LinkedProgram<'table>,
	wall_list: Vec<(u32, Digest)>,
}

impl<'table> ReachGraph<'table> {
	pub fn explain(&self, reach: &mut ProgramReach, earlier: &EarlierProgram) {
		explain(&self.graph, &self.harness_list, reach, earlier);
	}

	fn leaf_list(&self) -> Vec<Option<Digest>> {
		let mut found = vec![None; self.graph.node_count()];
		for (node, wall) in &self.wall_list {
			if let Some(place) = found.get_mut(index(*node)) {
				*place = Some(*wall);
			}
		}
		found
	}

	fn main_digest(&self, fold: &mut Fold<'_, '_>) -> Result<Digest, Undecided> {
		match self.graph.defined(Digest::of(MAIN)) {
			Some(node) => fold.reach(node),
			None if self.graph.defined(Digest::of(START)).is_some() => Ok(Digest::default()),
			None => Err(Undecided::NoStart),
		}
	}

	#[must_use]
	pub fn mark_list(&self) -> Vec<u64> {
		mark_list(&self.graph)
	}

	pub fn new(
		link: &'table Link,
		program: &'table LinkedProgram<'table>,
		table_list: &'table [Arc<AtomTable>],
	) -> Result<Self, Undecided> {
		link.rewired()?;
		let graph = AtomGraph::new(table_list, program)?;
		own_program(&graph)?;
		let harness_list = harness_list(&graph, link.descriptor_line.as_ref());
		let mut leaf_list = vec![None; graph.node_count()];
		for harness in &harness_list {
			if let Some(place) = leaf_list.get_mut(index(harness.node)) {
				*place = Some(Digest::default());
			}
		}
		let mut fold = Fold::new(&graph, leaf_list)?;
		let wall_list = harness_list
			.iter()
			.map(|harness| Ok((harness.node, harness.wall(&graph, &mut fold)?)))
			.collect::<Result<Vec<_>, Undecided>>()?;
		Ok(Self {
			graph,
			harness_list,
			link,
			program,
			wall_list,
		})
	}

	pub fn program_reach(&self, flag: Option<&FlagMap>) -> Result<ProgramReach, Undecided> {
		let mut fold = Fold::new(&self.graph, self.leaf_list())?;
		let root = root_key(self.link, self.program, &self.graph, &mut fold)?;
		let main = key(REACH_DOMAIN, self.main_digest(&mut fold)?);
		let mut test_map = self.test_map(&mut fold)?;
		let mut entry_list = Vec::new();
		if let Some(known) = flag {
			let label = LabelMap::new(&self.graph, &mut fold)?;
			let mut leaf_list = self.leaf_list();
			for (node, text) in &label.label_map {
				if let Some(place) = leaf_list.get_mut(index(*node)) {
					*place = Some(label_digest(text));
				}
			}
			let mut entry_fold = Fold::new(&self.graph, leaf_list)?;
			entry_list = told_entry_list(known, &label, &mut entry_fold)?;
			for (name, entry) in self.test_map(&mut entry_fold)? {
				if let Some(test) = test_map.get_mut(&name) {
					test.descriptor = entry.reach;
				}
			}
		}
		Ok(ProgramReach {
			earlier: None,
			entry_list,
			main,
			root,
			whole: whole(&root, &main, &test_map),
			test_map,
		})
	}

	fn test_map(&self, fold: &mut Fold<'_, '_>) -> Result<BTreeMap<String, TestReach>, Undecided> {
		let mut found: BTreeMap<&str, Vec<Digest>> = BTreeMap::new();
		for descriptor in self
			.harness_list
			.iter()
			.flat_map(|harness| &harness.descriptor_list)
		{
			let reach = descriptor_digest(&self.graph, fold, descriptor)?;
			for name in &descriptor.name_list {
				found.entry(name).or_default().push(reach);
			}
		}
		Ok(found
			.into_iter()
			.map(|(name, reach_list)| {
				let mut encoder = Encoder::default();
				encoder.restart("test");
				for reach in reach_list {
					encoder.push_digest(reach);
				}
				let reach = key(REACH_DOMAIN, encoder.digest());
				let test = TestReach {
					cause: None,
					descriptor: reach,
					reach,
				};
				(name.to_owned(), test)
			})
			.collect())
	}
}

fn descriptor_digest(
	graph: &AtomGraph<'_>,
	fold: &mut Fold<'_, '_>,
	descriptor: &Descriptor,
) -> Result<Digest, Undecided> {
	let mut encoder = Encoder::default();
	encoder.restart("descriptor reach");
	encoder.push_digest(descriptor.own);
	for edge in graph.edge_list(descriptor.node) {
		encoder.push_digest(match edge {
			Edge::Leaf(leaf) => graph.name(leaf),
			Edge::Node(node) => fold.reach(node)?,
		});
	}
	Ok(encoder.digest())
}

fn told_entry_list(
	flag: &FlagMap,
	label: &LabelMap,
	fold: &mut Fold<'_, '_>,
) -> Result<Vec<Entry>, Undecided> {
	flag.name_list
		.iter()
		.map(|name_list| {
			let mut found = BTreeMap::new();
			for name in name_list {
				let node_list = label.node_map.get(&Digest::of(name)).ok_or_else(|| {
					Undecided::UnknownFunction(String::from_utf8_lossy(name).into_owned())
				})?;
				for node in node_list {
					let text = label.label_map.get(node).map_or("", String::as_str);
					let _: Option<Digest> = found.insert(text, fold.through(*node)?);
				}
			}
			let mut encoder = KeyEncoder::new(ENTRY_DOMAIN, VERSION);
			for digest in found.values() {
				encoder.push_byte_list(&digest.to_byte_array());
			}
			Ok(Entry {
				hash: encoder.key(),
				label: found
					.keys()
					.copied()
					.collect::<Vec<_>>()
					.join(LABEL_SEPARATOR),
			})
		})
		.collect()
}

fn own_program(graph: &AtomGraph<'_>) -> Result<(), Undecided> {
	let name = Digest::of(MAIN);
	let print_list = graph.print_list(name);
	match graph.held().holding(name, &print_list) {
		Holding::Absent | Holding::Foreign if !print_list.is_empty() => {
			Err(Undecided::OtherProgram)
		}
		Holding::Absent | Holding::Foreign | Holding::Held(_) | Holding::Unknown => Ok(()),
	}
}

pub fn program_reach(
	link: &Link,
	program: &LinkedProgram<'_>,
	table_list: &[Arc<AtomTable>],
	flag: Option<&FlagMap>,
) -> Result<ProgramReach, Undecided> {
	ReachGraph::new(link, program, table_list)?.program_reach(flag)
}

fn whole(root: &Key, main: &Key, test_map: &BTreeMap<String, TestReach>) -> Key {
	let mut encoder = KeyEncoder::new("check-reach-whole", VERSION);
	encoder.push_key(root);
	encoder.push_key(main);
	for (name, test) in test_map {
		encoder.push_text(name);
		encoder.push_key(&test.reach);
	}
	encoder.key()
}
