use setting::{Check, Kind};

#[derive(Clone, Copy)]
pub(crate) struct CheckReach<'check> {
	pub check: &'check Check,
}

impl<'check> CheckReach<'check> {
	pub(crate) fn imports_the_project(self) -> bool {
		self.is_own_command() || !self.package_env().is_empty()
	}

	pub(crate) const fn is_own_command(self) -> bool {
		self.check.preset.is_none() && matches!(self.check.kind, Kind::Command(_))
	}

	pub(crate) fn lives_in_environment(self) -> bool {
		self.searches_freely() || !self.package_env().is_empty()
	}

	pub(crate) fn package_env(self) -> &'check [String] {
		match &self.check.kind {
			Kind::Command(command) => &command.package_env,
			Kind::Format(_) | Kind::Policy(_) | Kind::Test(_) => &[],
		}
	}

	pub(crate) const fn searches_freely(self) -> bool {
		self.check.preset.is_none()
			|| match &self.check.kind {
				Kind::Command(command) => command.compiles,
				Kind::Format(_) | Kind::Policy(_) => false,
				Kind::Test(_) => true,
			}
	}
}
