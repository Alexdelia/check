use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use object::{Atom, AtomTable, Digest, DigestMap, Encoder, Target};

use crate::Undecided;
use crate::definition_map::DefinitionMap;
use crate::group::{Group, choice, shaped};
use crate::number::{index, small};

const UNDEFINED: u32 = u32::MAX;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Edge {
	Leaf(LinkName),
	Node(u32),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct LinkName {
	pub name: u32,
	pub table: u32,
}

#[derive(Debug)]
pub(crate) struct AtomGraph<'table> {
	definition_map: DefinitionMap,
	first_group: u32,
	first_list: Vec<u32>,
	group_list: Vec<Group>,
	meaning_list: Vec<Vec<u32>>,
	table_list: &'table [Arc<AtomTable>],
	table_of_node: Vec<u32>,
	weak_map: BTreeMap<(u32, u32), u32>,
}

impl<'table> AtomGraph<'table> {
	fn add_group(&mut self, group: Group) -> Result<u32, Undecided> {
		let node = self
			.first_group
			.checked_add(small(self.group_list.len())?)
			.filter(|node| *node != UNDEFINED)
			.ok_or(Undecided::TooLarge)?;
		self.group_list.push(group);
		Ok(node)
	}

	fn add_weak_list(&mut self) -> Result<(), Undecided> {
		let mut weak_set = BTreeSet::new();
		for (at, table) in (0..).zip(self.table_list) {
			for atom in 0..small(table.atom_list.len())? {
				for target in table.target_list(atom) {
					if let Target::WeakName(name) = *target {
						let _: bool = weak_set.insert((at, name));
					}
				}
			}
		}
		if weak_set.is_empty() {
			return Ok(());
		}
		let wanted_set = self.wanted_set();
		for (table, name) in weak_set {
			let node = self.meaning(table, name);
			let id = self.name(LinkName { name, table });
			if node != UNDEFINED {
				let mut encoder = Encoder::default();
				encoder.restart("weak");
				encoder.push_tag(u8::from(wanted_set.contains(&id)));
				let group = self.add_group(Group {
					is_choice: false,
					node_list: vec![node],
					own: encoder.digest(),
					shape_list: Vec::new(),
				})?;
				let _: Option<u32> = self.weak_map.insert((table, name), group);
			}
		}
		Ok(())
	}

	pub(crate) fn atom(&self, node: u32) -> Option<(&'table AtomTable, u32, Atom)> {
		let at = self.table_of_node.get(index(node))?;
		let table = self.table_list.get(index(*at))?;
		let atom = node.checked_sub(*self.first_list.get(index(*at))?)?;
		Some((table, atom, *table.atom_list.get(index(atom))?))
	}

	pub(crate) fn defined(&self, name: Digest) -> Option<u32> {
		self.definition_map
			.first_map
			.get(&name)
			.map(|definition| definition.node)
	}

	pub(crate) fn edge(&self, node: u32, position: usize) -> Option<Edge> {
		let Some(at) = self.table_of_node.get(index(node)).copied() else {
			let group = self.group(node)?;
			return group.node_list.get(position).copied().map(Edge::Node);
		};
		let table = self.table_list.get(index(at))?;
		let first = *self.first_list.get(index(at))?;
		let target = table.target_list(node.checked_sub(first)?).get(position)?;
		Some(match *target {
			Target::Atom(atom) => Edge::Node(first.saturating_add(atom)),
			Target::Name(name) => named_edge(at, name, self.meaning(at, name)),
			Target::WeakName(name) => {
				let group = self.weak_map.get(&(at, name)).copied();
				named_edge(at, name, group.unwrap_or(UNDEFINED))
			}
		})
	}

	pub(crate) fn edge_list(&self, node: u32) -> impl Iterator<Item = Edge> {
		(0..).map_while(move |position| self.edge(node, position))
	}

	fn group(&self, node: u32) -> Option<&Group> {
		self.group_list
			.get(index(node.checked_sub(self.first_group)?))
	}

	fn meaning(&self, table: u32, name: u32) -> u32 {
		self.meaning_list
			.get(index(table))
			.and_then(|list| list.get(index(name)))
			.copied()
			.unwrap_or(UNDEFINED)
	}

	pub(crate) fn name(&self, leaf: LinkName) -> Digest {
		self.table_list
			.get(index(leaf.table))
			.and_then(|found| found.name(leaf.name))
			.unwrap_or_default()
	}

	pub(crate) fn new(table_list: &'table [Arc<AtomTable>]) -> Result<Self, Undecided> {
		let mut first_list = Vec::with_capacity(table_list.len());
		let mut table_of_node = Vec::new();
		for (at, table) in (0..).zip(table_list) {
			first_list.push(small(table_of_node.len())?);
			let end = table_of_node.len().saturating_add(table.atom_list.len());
			table_of_node.resize(end, at);
		}
		let definition_map = DefinitionMap::new(table_list, &first_list)?;
		let mut graph = Self {
			definition_map: DefinitionMap::default(),
			first_group: small(table_of_node.len())?,
			first_list,
			group_list: Vec::new(),
			meaning_list: Vec::with_capacity(table_list.len()),
			table_list,
			table_of_node,
			weak_map: BTreeMap::new(),
		};
		let mut group_map = DigestMap::default();
		for table in table_list {
			let meaning_list = table
				.name_list
				.iter()
				.map(|name| graph.resolved(*name, &definition_map, &mut group_map))
				.collect::<Result<Vec<_>, _>>()?;
			graph.meaning_list.push(meaning_list);
		}
		graph.add_weak_list()?;
		graph.definition_map = definition_map;
		Ok(graph)
	}

	pub(crate) fn node(&self, table: usize, atom: u32) -> Option<u32> {
		self.first_list.get(table)?.checked_add(atom)
	}

	pub(crate) const fn node_count(&self) -> usize {
		self.table_of_node
			.len()
			.saturating_add(self.group_list.len())
	}

	pub(crate) fn one(&self, node: u32, digest_list: &[Option<Digest>]) -> Option<Digest> {
		let group = self.group(node).filter(|group| group.is_choice)?;
		let digest = |member: &u32| digest_list.get(index(*member)).copied().flatten();
		let reach = digest(group.node_list.first()?)?;
		let shape = *group.shape_list.first()?;
		let is_even = group.shape_list.iter().all(|other| *other == shape)
			&& group
				.node_list
				.iter()
				.all(|member| digest(member) == Some(reach));
		is_even.then(|| shaped(shape, reach))
	}

	pub(crate) fn own(&self, node: u32) -> Digest {
		self.atom(node).map_or_else(
			|| {
				self.group(node)
					.map_or_else(Digest::default, |group| group.own)
			},
			|(_, _, atom)| atom.own,
		)
	}

	fn resolved(
		&mut self,
		name: Digest,
		definition_map: &DefinitionMap,
		group_map: &mut DigestMap<u32>,
	) -> Result<u32, Undecided> {
		let Some(first) = definition_map.first_map.get(&name) else {
			return Ok(UNDEFINED);
		};
		let several = definition_map.several_map.get(&name);
		if several.is_none() && first.is_plain() {
			return Ok(first.node);
		}
		if let Some(known) = group_map.get(&name) {
			return Ok(*known);
		}
		let node = self.add_group(choice(several.map_or(&[*first], Vec::as_slice)))?;
		let _: Option<u32> = group_map.insert(name, node);
		Ok(node)
	}

	pub(crate) const fn table_list(&self) -> &'table [Arc<AtomTable>] {
		self.table_list
	}

	pub(crate) fn text(&self, leaf: LinkName) -> &'table [u8] {
		self.table_list
			.get(index(leaf.table))
			.map_or(&[], |found| found.text(leaf.name))
	}

	fn wanted_set(&self) -> BTreeSet<Digest> {
		self.table_list
			.iter()
			.flat_map(|table| {
				(0..)
					.zip(&table.atom_list)
					.flat_map(|(atom, _)| table.target_list(atom))
					.filter_map(|target| match *target {
						Target::Name(name) => table.name(name),
						Target::Atom(_) | Target::WeakName(_) => None,
					})
			})
			.collect()
	}
}

const fn named_edge(table: u32, name: u32, node: u32) -> Edge {
	if node == UNDEFINED {
		Edge::Leaf(LinkName { name, table })
	} else {
		Edge::Node(node)
	}
}
