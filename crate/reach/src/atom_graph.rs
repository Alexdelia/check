use std::collections::BTreeMap;
use std::sync::Arc;

use object::{Atom, AtomTable, Digest, DigestMap, LinkedProgram, Target};

use crate::Undecided;
use crate::definition_map::DefinitionMap;
use crate::group::{Group, choice, shaped};
use crate::held_name::{HeldName, Holding};
use crate::number::{index, small};
use crate::table_print::TablePrint;
use crate::weak_name::{WeakPlace, weak_group_list};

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
	definition_map: DefinitionMap<'table>,
	first_group: u32,
	first_list: Vec<u32>,
	group_list: Vec<Group>,
	held: HeldName<'table>,
	meaning_list: Vec<Vec<u32>>,
	table_list: &'table [Arc<AtomTable>],
	table_of_node: Vec<u32>,
	weak_map: BTreeMap<WeakPlace, u32>,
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
		for (place, group) in weak_group_list(self)? {
			let node = self.add_group(group)?;
			let _: Option<u32> = self.weak_map.insert(place, node);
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
			Target::Name(name) => named_edge(at, name, self.meaning(index(at), name)),
			Target::WeakName(name) => {
				let group = self.weak_map.get(&(at, name)).copied();
				named_edge(at, name, group)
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

	pub(crate) const fn held(&self) -> &HeldName<'table> {
		&self.held
	}

	pub(crate) fn meaning(&self, table: usize, name: u32) -> Option<u32> {
		self.meaning_list
			.get(table)
			.and_then(|list| list.get(index(name)))
			.copied()
			.filter(|node| *node != UNDEFINED)
	}

	pub(crate) fn must_be_even(&self, node: u32) -> Option<Digest> {
		self.group(node)
			.filter(|group| group.must_be_even && group.node_list.len() > 1)
			.map(|group| group.name)
	}

	pub(crate) fn name(&self, leaf: LinkName) -> Digest {
		self.table_list
			.get(index(leaf.table))
			.and_then(|found| found.name(leaf.name))
			.unwrap_or_default()
	}

	pub(crate) fn new(
		table_list: &'table [Arc<AtomTable>],
		program: &'table LinkedProgram<'table>,
	) -> Result<Self, Undecided> {
		let mut first_list = Vec::with_capacity(table_list.len());
		let mut table_of_node = Vec::new();
		for (at, table) in (0..).zip(table_list) {
			first_list.push(small(table_of_node.len())?);
			let end = table_of_node.len().saturating_add(table.atom_list.len());
			table_of_node.resize(end, at);
		}
		let definition_map = DefinitionMap::new(table_list, &first_list)?;
		let several_list = definition_map.several_map.keys().copied();
		let held = HeldName::new(table_list, program, several_list);
		let mut graph = Self {
			definition_map: DefinitionMap::default(),
			first_group: small(table_of_node.len())?,
			first_list,
			group_list: Vec::new(),
			held,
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

	pub(crate) fn print_list(&self, name: Digest) -> Vec<Option<TablePrint<'table>>> {
		self.definition_map
			.of(name)
			.iter()
			.map(|definition| definition.print)
			.collect()
	}

	fn resolved(
		&mut self,
		name: Digest,
		definition_map: &DefinitionMap<'_>,
		group_map: &mut DigestMap<u32>,
	) -> Result<u32, Undecided> {
		let Some(first) = definition_map.first_map.get(&name) else {
			return Ok(UNDEFINED);
		};
		let definition_list = definition_map.of(name);
		if definition_list.len() == 1 && first.is_plain() {
			return Ok(first.node);
		}
		if let Some(known) = group_map.get(&name) {
			return Ok(*known);
		}
		let print_list: Vec<Option<TablePrint<'_>>> = definition_list
			.iter()
			.map(|definition| definition.print)
			.collect();
		let holding = self.held.holding(name, &print_list);
		let held = match &holding {
			Holding::Held(position_list) => match position_list.as_slice() {
				[position] => definition_list.get(*position),
				_ => None,
			},
			Holding::Absent | Holding::Foreign | Holding::Unknown => None,
		};
		let node = match held {
			Some(definition) if definition.is_plain() => definition.node,
			Some(_) | None => self.add_group(choice(name, definition_list, &holding))?,
		};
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

	pub(crate) fn text_of(&self, name: Digest) -> String {
		self.table_list
			.iter()
			.find_map(|table| {
				let at = table.name_list.iter().position(|known| *known == name)?;
				Some(table.text(u32::try_from(at).ok()?))
			})
			.map_or_else(String::new, |text| {
				String::from_utf8_lossy(text).into_owned()
			})
	}
}

fn named_edge(table: u32, name: u32, node: Option<u32>) -> Edge {
	node.map_or(Edge::Leaf(LinkName { name, table }), Edge::Node)
}
