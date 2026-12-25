#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct SeedReport {
	pub byte: u64,
	pub file: usize,
	pub package: usize,
	pub unit: usize,
}

impl SeedReport {
	pub(crate) const fn with(self, other: Self) -> Self {
		Self {
			byte: self.byte.saturating_add(other.byte),
			file: self.file.saturating_add(other.file),
			package: self.package.saturating_add(other.package),
			unit: self.unit.saturating_add(other.unit),
		}
	}
}
