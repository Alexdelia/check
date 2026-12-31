use std::collections::BTreeSet;
use std::slice::Iter;

use object::{AtomTable, Binding, is_mangled};

use crate::atom_graph::AtomGraph;
use crate::number::index;

pub(crate) const LINKER_LIST: [Linker; 2] = [Linker::Lld, Linker::Gnu];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Linker {
	Gnu,
	Lld,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Trust {
	EveryName,
	MangledName,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct MemberPlace {
	pub member: usize,
	pub table: usize,
}

struct OpenMember<'table> {
	table: usize,
	wanted: Iter<'table, u32>,
}

#[derive(Debug)]
pub(crate) struct Walked {
	pub asked_at_list: Vec<Option<usize>>,
	pub rank_list: Vec<Option<usize>>,
}

pub(crate) struct Walk<'graph, 'table> {
	at: MemberPlace,
	first_list: &'graph [usize],
	found: Walked,
	graph: &'graph AtomGraph<'table>,
	is_defined_list: Vec<bool>,
	linker: Linker,
	next_rank: usize,
	pass: usize,
	trust: Trust,
	waiting_set: BTreeSet<(usize, usize, usize)>,
}

impl<'graph, 'table> Walk<'graph, 'table> {
	fn answer(&mut self, node: u32) -> Option<MemberPlace> {
		let now = (self.at.table, self.at.member);
		let graph = self.graph;
		for place in graph.definer_place_list(node) {
			let here = (place.table, place.member);
			match self.linker {
				Linker::Lld if here <= now => return Some(place),
				Linker::Gnu if place.table < self.at.table => {}
				Linker::Gnu | Linker::Lld => {
					let is_behind = place.table == self.at.table && here <= now;
					let pass = if place.table == self.at.table {
						self.pass.saturating_add(usize::from(is_behind))
					} else {
						0
					};
					let _: bool = self.waiting_set.insert((place.table, pass, place.member));
				}
			}
		}
		None
	}

	fn ask(&mut self, table: usize, name: u32) -> Option<MemberPlace> {
		let node = self.graph.meaning(table, name)?;
		let asked_at = self.found.asked_at_list.get_mut(index(node))?;
		let is_new = asked_at.is_none();
		let _: &mut usize = asked_at.get_or_insert(self.at.table);
		if !is_new || self.is_defined(node) || !self.is_trusted(table, name) {
			return None;
		}
		self.answer(node)
	}

	fn is_defined(&self, node: u32) -> bool {
		self.is_defined_list.get(index(node)) == Some(&true)
	}

	fn is_needed(&self, place: MemberPlace) -> bool {
		self.rank_place(place)
			.and_then(|at| self.found.rank_list.get(at))
			== Some(&None)
			&& self
				.table(place.table)
				.into_iter()
				.flat_map(|table| table.defined_by(place.member))
				.filter(|definition| {
					definition.binding != Binding::Local
						&& self.is_trusted(place.table, definition.name)
				})
				.filter_map(|definition| self.graph.meaning(place.table, definition.name))
				.any(|node| {
					!self.is_defined(node)
						&& self
							.found
							.asked_at_list
							.get(index(node))
							.is_some_and(Option::is_some)
				})
	}

	fn is_trusted(&self, table: usize, name: u32) -> bool {
		self.trust == Trust::EveryName
			|| self
				.table(table)
				.is_some_and(|found| is_mangled(found.text(name)))
	}

	pub(crate) fn new(
		graph: &'graph AtomGraph<'table>,
		first_list: &'graph [usize],
		member_count: usize,
		(linker, trust): (Linker, Trust),
	) -> Self {
		Self {
			at: MemberPlace::default(),
			first_list,
			found: Walked {
				asked_at_list: vec![None; graph.node_count()],
				rank_list: vec![None; member_count],
			},
			graph,
			is_defined_list: vec![false; graph.node_count()],
			linker,
			next_rank: 0,
			pass: 0,
			trust,
			waiting_set: BTreeSet::new(),
		}
	}

	fn next_waiting(&mut self) -> Option<MemberPlace> {
		let now = self.at.table;
		let mut waiting = self.waiting_set.range((now, 0, 0)..);
		let (table, pass, member) = *waiting.next().filter(|(table, _, _)| *table == now)?;
		let _: bool = self.waiting_set.remove(&(table, pass, member));
		self.pass = pass;
		Some(MemberPlace { member, table })
	}

	fn open(&mut self, place: MemberPlace) -> Option<OpenMember<'table>> {
		let at = self.rank_place(place)?;
		*self.found.rank_list.get_mut(at)? = Some(self.next_rank);
		self.next_rank = self.next_rank.saturating_add(1);
		let table = self.table(place.table)?;
		for definition in table.defined_by(place.member) {
			if definition.binding == Binding::Local {
				continue;
			}
			let node = self.graph.meaning(place.table, definition.name);
			if let Some(is_defined) =
				node.and_then(|known| self.is_defined_list.get_mut(index(known)))
			{
				*is_defined = true;
			}
		}
		Some(OpenMember {
			table: place.table,
			wanted: table.wanted_by(place.member).iter(),
		})
	}

	fn rank_place(&self, place: MemberPlace) -> Option<usize> {
		self.first_list.get(place.table)?.checked_add(place.member)
	}

	pub(crate) fn run(mut self) -> Walked {
		for (now, table) in self.graph.table_list().iter().enumerate() {
			self.at = MemberPlace {
				member: 0,
				table: now,
			};
			self.pass = 0;
			if table.member_list.is_empty() {
				self.take(self.at);
				continue;
			}
			while let Some(place) = self.next_waiting() {
				self.at = place;
				if self.is_needed(place) {
					self.take(place);
				}
			}
		}
		self.found
	}

	fn table(&self, table: usize) -> Option<&'table AtomTable> {
		self.graph.table_list().get(table).map(AsRef::as_ref)
	}

	fn take(&mut self, start: MemberPlace) {
		let mut open_list: Vec<OpenMember<'table>> = self.open(start).into_iter().collect();
		while let Some(last) = open_list.last_mut() {
			let table = last.table;
			let Some(name) = last.wanted.next() else {
				let _: Option<OpenMember<'table>> = open_list.pop();
				continue;
			};
			let next = self.ask(table, *name).and_then(|place| self.open(place));
			open_list.extend(next);
		}
	}
}
