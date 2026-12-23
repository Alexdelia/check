use crate::Access;

const NEVER: u64 = u64::MAX;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Moment {
	Absent,
	Create,
	List,
	Read,
	Stat,
	Write,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PathUse {
	absent: u64,
	create: u64,
	list: u64,
	read: u64,
	stat: u64,
	write: u64,
}

impl Default for PathUse {
	fn default() -> Self {
		Self {
			absent: NEVER,
			create: NEVER,
			list: NEVER,
			read: NEVER,
			stat: NEVER,
			write: NEVER,
		}
	}
}

impl PathUse {
	pub(crate) fn access(&self) -> Option<Access> {
		let own = self.own_since();
		if self.list < own {
			Some(Access::List)
		} else if self.read < own {
			Some(Access::Read)
		} else if self.stat < own {
			Some(Access::Stat)
		} else if self.absent < own && own == NEVER {
			Some(Access::Absent)
		} else {
			None
		}
	}

	pub(crate) const fn is_listed(&self) -> bool {
		self.list != NEVER
	}

	pub(crate) fn is_modified_input(&self) -> bool {
		self.is_own() && self.read < self.own_since()
	}

	pub(crate) fn is_own(&self) -> bool {
		self.own_since() != NEVER
	}

	pub(crate) fn note(&mut self, moment: Moment, line: u64) {
		let at = moment.order_in_line(line);
		let first = match moment {
			Moment::Absent => &mut self.absent,
			Moment::Create => &mut self.create,
			Moment::List => &mut self.list,
			Moment::Read => &mut self.read,
			Moment::Stat => &mut self.stat,
			Moment::Write => &mut self.write,
		};
		*first = at.min(*first);
	}

	fn own_since(&self) -> u64 {
		if self.absent < self.create {
			self.write.min(self.create)
		} else {
			self.write
		}
	}
}

impl Moment {
	const fn order_in_line(self, line: u64) -> u64 {
		let order = match self {
			Self::Create => 0,
			Self::Absent | Self::List | Self::Read | Self::Stat => 1,
			Self::Write => 2,
		};
		line.saturating_mul(4).saturating_add(order)
	}
}
