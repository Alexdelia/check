use crate::Access;

pub(crate) const NEVER: u64 = u64::MAX;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Moment {
	Absent,
	Create,
	Exist,
	Keep,
	List,
	Mode,
	Read,
	Stat,
	Take,
	Write,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PathUse {
	absent: u64,
	create: u64,
	exist: u64,
	keep: u64,
	list: u64,
	mode: u64,
	read: u64,
	stat: u64,
	take: u64,
	write: u64,
}

impl Default for PathUse {
	fn default() -> Self {
		Self {
			absent: NEVER,
			create: NEVER,
			exist: NEVER,
			keep: NEVER,
			list: NEVER,
			mode: NEVER,
			read: NEVER,
			stat: NEVER,
			take: NEVER,
			write: NEVER,
		}
	}
}

impl PathUse {
	pub(crate) const fn absent_since(self, moment: u64) -> Self {
		Self {
			absent: moment,
			..self
		}
	}

	pub(crate) fn access(&self) -> Option<Access> {
		let own = self.own_since();
		if self.list < own {
			Some(Access::List)
		} else if self.read < own {
			Some(Access::Read)
		} else if self.stat.min(self.mode) < own {
			Some(Access::Stat)
		} else if self.absent < own {
			Some(Access::Absent)
		} else {
			None
		}
	}

	fn first_change(&self) -> u64 {
		self.write.min(self.create).min(self.keep)
	}

	pub(crate) fn first_moment(&self) -> u64 {
		self.first_change()
			.min(self.first_sight())
			.min(self.absent)
			.min(self.mode)
	}

	fn first_sight(&self) -> u64 {
		self.first_sight_of_content().min(self.exist).min(self.stat)
	}

	fn first_sight_of_content(&self) -> u64 {
		self.list.min(self.read)
	}

	pub(crate) fn is_modified_input(&self) -> bool {
		let own = self.own_since();
		let judged = self.list.min(self.read).min(self.stat);
		let is_content_changed = self.is_written() && judged < own;
		let is_mode_changed = judged < self.mode && self.mode < own;
		let was_needed = self.exist < self.first_change().min(self.absent);
		is_content_changed || is_mode_changed || was_needed
	}

	pub(crate) fn is_overwritten_unread(&self) -> bool {
		let own = self.own_since();
		let needed = self.first_sight_of_content().min(self.keep).min(self.mode);
		self.is_own() && own < needed.min(self.take)
	}

	pub(crate) fn is_own(&self) -> bool {
		self.own_since() != NEVER
	}

	pub(crate) fn is_written(&self) -> bool {
		self.keep != NEVER || self.is_own()
	}

	pub(crate) const fn listed_since(&self) -> u64 {
		self.list
	}

	pub(crate) fn merge(&mut self, other: &Self) {
		self.list = self.list.min(other.list);
		self.mode = self.mode.min(other.mode);
		self.read = self.read.min(other.read);
		self.stat = self.stat.min(other.stat);
		self.merge_change(other);
	}

	pub(crate) fn merge_change(&mut self, other: &Self) {
		self.absent = self.absent.min(other.absent);
		self.create = self.create.min(other.create);
		self.exist = self.exist.min(other.exist);
		self.keep = self.keep.min(other.keep);
		self.take = self.take.min(other.take);
		self.write = self.write.min(other.write);
	}

	pub(crate) fn new_since(&self) -> u64 {
		let change = self.first_change();
		if self.absent < change && change < self.first_sight() {
			change
		} else {
			NEVER
		}
	}

	pub(crate) fn note(&mut self, moment: Moment, line: u64) {
		let at = moment.order_in_line(line);
		let first = match moment {
			Moment::Absent => &mut self.absent,
			Moment::Create => &mut self.create,
			Moment::Exist => &mut self.exist,
			Moment::Keep => &mut self.keep,
			Moment::List => &mut self.list,
			Moment::Mode => &mut self.mode,
			Moment::Read => &mut self.read,
			Moment::Stat => &mut self.stat,
			Moment::Take => &mut self.take,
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

	pub(crate) fn was_changed_before(&self, moment: u64) -> bool {
		self.first_change() < moment
	}
}

impl Moment {
	const fn order_in_line(self, line: u64) -> u64 {
		let order = match self {
			Self::Create => 0,
			Self::Absent | Self::Exist | Self::List | Self::Read | Self::Stat | Self::Take => 1,
			Self::Keep | Self::Mode | Self::Write => 2,
		};
		line.saturating_mul(4).saturating_add(order)
	}
}
