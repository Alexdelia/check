use crate::atom_graph::AtomGraph;
use crate::link_walk::{LINKER_LIST, Linker, MemberPlace, Trust, Walk, Walked};

const GNU_BIT: u8 = 2;
const LLD_BIT: u8 = 1;

#[derive(Debug, Default)]
pub(crate) struct Taken {
	first_list: Vec<usize>,
	gnu_order: Vec<Option<usize>>,
	lld_order: Vec<Option<usize>>,
}

impl Taken {
	pub(crate) fn new(graph: &AtomGraph<'_>) -> Self {
		let mut count = 0_usize;
		let mut first_list = Vec::with_capacity(graph.table_list().len());
		for table in graph.table_list() {
			first_list.push(count);
			count = count.saturating_add(table.member_list.len().max(1));
		}
		let mut found = Self {
			first_list,
			gnu_order: vec![None; count],
			lld_order: Vec::new(),
		};
		let lld_order = found.walked(graph, Linker::Lld, Trust::EveryName).rank_list;
		found.gnu_order = found.walked(graph, Linker::Gnu, Trust::EveryName).rank_list;
		found.lld_order = lld_order;
		found
	}

	pub(crate) fn rank(&self, linker: Linker, place: MemberPlace) -> Option<usize> {
		let list = match linker {
			Linker::Gnu => &self.gnu_order,
			Linker::Lld => &self.lld_order,
		};
		*list.get(self.slot(place)?)?
	}

	pub(crate) fn slot(&self, place: MemberPlace) -> Option<usize> {
		self.first_list.get(place.table)?.checked_add(place.member)
	}

	pub(crate) fn walked(&self, graph: &AtomGraph<'_>, linker: Linker, trust: Trust) -> Walked {
		Walk::new(
			graph,
			&self.first_list,
			self.gnu_order.len(),
			(linker, trust),
		)
		.run()
	}

	pub(crate) fn way(&self, place: MemberPlace) -> u8 {
		LINKER_LIST
			.into_iter()
			.filter(|linker| self.rank(*linker, place).is_some())
			.map(|linker| match linker {
				Linker::Gnu => GNU_BIT,
				Linker::Lld => LLD_BIT,
			})
			.sum()
	}
}
