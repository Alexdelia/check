use crate::architecture::Architecture;
use crate::deed::Deed;

pub(crate) const NONE: u32 = u32::MAX;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Call {
	aarch64: u32,
	deed: Deed,
	i386: u32,
	name: &'static str,
	x86_64: u32,
}

impl Call {
	#[must_use]
	pub const fn deed(&self) -> Deed {
		self.deed
	}

	#[must_use]
	pub const fn name(&self) -> &'static str {
		self.name
	}

	pub(crate) const fn new(name: &'static str, number_list: [u32; 3], deed: Deed) -> Self {
		let [x86_64, aarch64, i386] = number_list;
		Self {
			aarch64,
			deed,
			i386,
			name,
			x86_64,
		}
	}

	#[must_use]
	pub fn number(&self, architecture: Architecture) -> Option<u32> {
		let number = match architecture {
			Architecture::Aarch64 => self.aarch64,
			Architecture::I386 => self.i386,
			Architecture::X8664 => self.x86_64,
		};
		(number != NONE).then_some(number)
	}
}
