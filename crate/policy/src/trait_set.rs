#[derive(Clone, Copy, Debug)]
pub(crate) struct TraitSet {
	pub name: &'static str,
	pub repairs: bool,
	pub text_only: bool,
	pub version: u32,
}

impl TraitSet {
	pub(crate) const fn repairing(self) -> Self {
		Self {
			repairs: true,
			..self
		}
	}

	pub(crate) const fn text(name: &'static str, version: u32) -> Self {
		Self {
			name,
			repairs: false,
			text_only: true,
			version,
		}
	}

	pub(crate) const fn with_binary(self) -> Self {
		Self {
			text_only: false,
			..self
		}
	}
}
