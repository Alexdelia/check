use std::ops::Range;

use object::{AtomKind, Digest, Encoder, Sample, is_harness_call, screen_path};

use crate::Undecided;
use crate::atom_graph::{AtomGraph, Edge};
use crate::fold::Fold;

const COMPILER_CALL_LIST: [&[u8]; 4] = [b"memcmp", b"memcpy", b"memmove", b"memset"];
const ENTRY_PATH: &str = "test::test_main";
const SEPARATOR: &str = "::";

#[derive(Debug)]
pub(crate) struct Descriptor {
	pub name_list: Vec<String>,
	pub node: u32,
	pub own: Digest,
}

#[derive(Debug)]
pub(crate) struct Harness {
	pub descriptor_list: Vec<Descriptor>,
	pub node: u32,
	pub other_list: Vec<Edge>,
}

struct Caller<'table> {
	crate_name: Option<String>,
	is_inlined: bool,
	name_list: Vec<&'table [u8]>,
}

struct Reader<'graph, 'table> {
	graph: &'graph AtomGraph<'table>,
	line: Option<&'graph Range<usize>>,
}

impl Harness {
	pub(crate) fn wall(
		&self,
		graph: &AtomGraph<'_>,
		fold: &mut Fold<'_, '_>,
	) -> Result<Digest, Undecided> {
		let mut encoder = Encoder::default();
		encoder.restart("harness");
		if !self.other_list.is_empty() {
			encoder.push_digest(graph.own(self.node));
			for edge in &self.other_list {
				let digest = match *edge {
					Edge::Leaf(leaf) => graph.name(leaf),
					Edge::Node(node) => fold.reach(node)?,
				};
				encoder.push_digest(digest);
			}
		}
		Ok(encoder.digest())
	}
}

impl<'table> Reader<'_, 'table> {
	fn caller(&self, node: u32) -> Option<Caller<'table>> {
		let (table, atom, _) = self.graph.atom(node)?;
		let name_list: Vec<&[u8]> = table
			.definition_of(atom)
			.iter()
			.map(|definition| table.text(definition.name))
			.collect();
		let path = name_list.iter().find_map(|name| screen_path(name));
		let mut caller = Caller {
			crate_name: path
				.as_deref()
				.and_then(|known| known.split_once(SEPARATOR))
				.map(|(crate_name, _)| crate_name.to_owned()),
			is_inlined: false,
			name_list,
		};
		let entry_list: Vec<&[u8]> = self
			.graph
			.edge_list(node)
			.filter_map(|edge| self.entry_name(&caller, edge))
			.collect();
		caller.is_inlined = !entry_list
			.iter()
			.any(|name| screen_path(name).is_some_and(|entry| entry.starts_with(ENTRY_PATH)));
		(!entry_list.is_empty()).then_some(caller)
	}

	fn descriptor(&self, caller: &Caller<'_>, node: u32) -> Option<Descriptor> {
		let (table, atom, _) = self.graph.atom(node)?;
		let sample = table.sample(atom)?;
		let path = table
			.definition_of(atom)
			.iter()
			.find_map(|definition| screen_path(table.text(definition.name)));
		let is_of_caller = path.as_deref().map_or(!caller.is_inlined, |known| {
			let crate_name = known.split_once(SEPARATOR).map(|(name, _)| name);
			crate_name == caller.crate_name.as_deref()
		});
		let name_list = test_name_list(path.as_deref(), &sample.text_list);
		(is_of_caller && !name_list.is_empty()).then(|| Descriptor {
			name_list,
			node,
			own: self.own(sample),
		})
	}

	fn entry_name(&self, caller: &Caller<'_>, edge: Edge) -> Option<&'table [u8]> {
		let is_entry = |name: &[u8], is_defined| {
			caller
				.name_list
				.iter()
				.any(|own| is_harness_call(own, name, is_defined))
		};
		match edge {
			Edge::Leaf(leaf) => Some(self.graph.text(leaf)).filter(|name| is_entry(name, false)),
			Edge::Node(node) => {
				let (table, atom, _) = self.graph.atom(node)?;
				table
					.definition_of(atom)
					.iter()
					.map(|definition| table.text(definition.name))
					.find(|name| table.member_list.is_empty() && is_entry(name, true))
			}
		}
	}

	fn harness(&self, node: u32) -> Option<Harness> {
		let caller = self.caller(node)?;
		let mut found = Harness {
			descriptor_list: Vec::new(),
			node,
			other_list: Vec::new(),
		};
		for edge in self.graph.edge_list(node) {
			let list = match edge {
				Edge::Leaf(_) => Vec::new(),
				Edge::Node(target) => self.list(&caller, target),
			};
			if list.is_empty() && !self.is_expected(&caller, edge) {
				found.other_list.push(edge);
			}
			found.descriptor_list.extend(list);
		}
		(!found.descriptor_list.is_empty()).then_some(found)
	}

	fn is_expected(&self, caller: &Caller<'_>, edge: Edge) -> bool {
		if self.entry_name(caller, edge).is_some() {
			return true;
		}
		match edge {
			Edge::Leaf(leaf) => COMPILER_CALL_LIST.contains(&self.graph.text(leaf)),
			Edge::Node(node) => self
				.graph
				.atom(node)
				.is_some_and(|(_, _, atom)| atom.kind == AtomKind::Unwind),
		}
	}

	fn list(&self, caller: &Caller<'_>, node: u32) -> Vec<Descriptor> {
		if self
			.graph
			.atom(node)
			.is_none_or(|(_, _, atom)| atom.kind == AtomKind::Code)
		{
			return Vec::new();
		}
		if let Some(descriptor) = self.descriptor(caller, node) {
			return vec![descriptor];
		}
		let found: Option<Vec<Descriptor>> = self
			.graph
			.edge_list(node)
			.map(|edge| match edge {
				Edge::Leaf(_) => None,
				Edge::Node(target) => self.descriptor(caller, target),
			})
			.collect();
		found.unwrap_or_default()
	}

	fn own(&self, sample: &Sample) -> Digest {
		let mut content = sample.content.clone();
		if let Some(line) = self.line.and_then(|line| content.get_mut(line.clone())) {
			line.fill(0);
		}
		let mut encoder = Encoder::default();
		encoder.restart("descriptor");
		encoder.push_byte_list(&content);
		encoder.push_digest(sample.rest);
		encoder.digest()
	}
}

pub(crate) fn harness_list(graph: &AtomGraph<'_>, line: Option<&Range<usize>>) -> Vec<Harness> {
	let reader = Reader { graph, line };
	(0..)
		.map_while(|node| graph.atom(node).map(|(_, _, atom)| (node, atom)))
		.filter(|(_, atom)| atom.is_harness)
		.filter_map(|(node, _)| reader.harness(node))
		.collect()
}

#[must_use]
pub fn line_place(sample: &Sample, line: &[u64]) -> Option<Range<usize>> {
	let wanted: Vec<u8> = line
		.iter()
		.flat_map(|number| number.to_le_bytes())
		.collect();
	let mut found = sample
		.content
		.windows(wanted.len().max(1))
		.enumerate()
		.filter(|(_, part)| *part == wanted);
	let (start, _) = found.next()?;
	let end = start.checked_add(wanted.len())?;
	found.next().is_none().then_some(start..end)
}

fn test_name_list(path: Option<&str>, text_list: &[String]) -> Vec<String> {
	let name = path
		.and_then(|found| found.split_once(SEPARATOR))
		.map(|(_, name)| name.to_owned());
	match name {
		Some(known) if text_list.is_empty() || text_list.contains(&known) => vec![known],
		Some(_) | None => name.into_iter().chain(text_list.iter().cloned()).collect(),
	}
}
