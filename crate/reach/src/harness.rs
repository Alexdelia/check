use std::ops::Range;

use object::{Digest, Encoder, Sample, Target, screen_path};

use crate::Undecided;
use crate::atom_graph::{AtomGraph, Edge};
use crate::fold::Fold;

const COMPILER_CALL_LIST: [&[u8]; 4] = [b"memcmp", b"memcpy", b"memmove", b"memset"];
const HARNESS_PATH: &str = "test::test_main";
const PERSONALITY: &[u8] = b"rust_eh_personality";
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

impl Reader<'_, '_> {
	fn descriptor(&self, node: u32) -> Option<Descriptor> {
		let (table, atom, _) = self.graph.atom(node)?;
		let sample = table.sample(atom)?;
		let path = table
			.definition_of(atom)
			.iter()
			.find_map(|definition| screen_path(table.text(definition.name)));
		let name_list = test_name_list(path.as_deref(), &sample.text_list);
		(!name_list.is_empty()).then(|| Descriptor {
			name_list,
			node,
			own: self.own(sample),
		})
	}

	fn harness(&self, node: u32) -> Harness {
		let mut found = Harness {
			descriptor_list: Vec::new(),
			node,
			other_list: Vec::new(),
		};
		for edge in self.graph.edge_list(node) {
			match edge {
				Edge::Leaf(leaf) if is_expected(self.graph.text(leaf)) => {}
				Edge::Leaf(_) => found.other_list.push(edge),
				Edge::Node(target) if self.is_harness_entry(target) => {}
				Edge::Node(target) => {
					let list = self.list(target);
					if list.is_empty() && !self.is_unwind_frame(target) {
						found.other_list.push(edge);
					}
					found.descriptor_list.extend(list);
				}
			}
		}
		found
	}

	fn is_harness_entry(&self, node: u32) -> bool {
		self.graph.atom(node).is_some_and(|(table, atom, _)| {
			table
				.definition_of(atom)
				.iter()
				.any(|definition| is_expected(table.text(definition.name)))
		})
	}

	fn is_unwind_frame(&self, node: u32) -> bool {
		self.graph.atom(node).is_some_and(|(table, atom, known)| {
			!known.is_code
				&& table.target_list(atom).iter().all(|target| match *target {
					Target::Atom(own) => own == atom,
					Target::Name(name) | Target::WeakName(name) => {
						table.text(name).ends_with(PERSONALITY)
					}
				})
		})
	}

	fn list(&self, node: u32) -> Vec<Descriptor> {
		if self
			.graph
			.atom(node)
			.is_none_or(|(_, _, atom)| atom.is_code)
		{
			return Vec::new();
		}
		if let Some(descriptor) = self.descriptor(node) {
			return vec![descriptor];
		}
		let found: Option<Vec<Descriptor>> = self
			.graph
			.edge_list(node)
			.map(|edge| match edge {
				Edge::Leaf(_) => None,
				Edge::Node(target) => self.descriptor(target),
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
		.map(|(node, _)| reader.harness(node))
		.collect()
}

fn is_expected(name: &[u8]) -> bool {
	COMPILER_CALL_LIST.contains(&name)
		|| screen_path(name).is_some_and(|path| path.starts_with(HARNESS_PATH))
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
