use std::collections::BTreeSet;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct OutsideInput {
	pub any_view_set: BTreeSet<String>,
	pub disk_only_set: BTreeSet<String>,
}

impl OutsideInput {
	#[must_use]
	pub fn contains(&self, name: &str) -> bool {
		self.any_view_set.contains(name) || self.disk_only_set.contains(name)
	}

	pub fn insert(&mut self, name: String, is_disk_only: bool) {
		let name_set = if is_disk_only {
			&mut self.disk_only_set
		} else {
			&mut self.any_view_set
		};
		let _: bool = name_set.insert(name);
	}

	#[must_use]
	pub fn is_empty(&self) -> bool {
		self.any_view_set.is_empty() && self.disk_only_set.is_empty()
	}

	#[must_use]
	pub fn with(mut self, other: &Self) -> Self {
		self.any_view_set.extend(other.any_view_set.iter().cloned());
		self.disk_only_set
			.extend(other.disk_only_set.iter().cloned());
		self
	}
}
