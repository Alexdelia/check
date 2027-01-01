#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct NixSource {
	pub attribute: Option<String>,
	pub file: Option<String>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ShellSetting {
	pub has_config: bool,
	pub input_list: Vec<String>,
	pub pass_env_list: Vec<String>,
	pub source: Option<ShellSource>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ShellSource {
	Command(Vec<String>),
	Nix(NixSource),
}

impl ShellSetting {
	#[must_use]
	pub fn attribute(&self) -> Option<&str> {
		match &self.source {
			Some(ShellSource::Nix(nix)) => nix.attribute.as_deref(),
			Some(ShellSource::Command(_)) | None => None,
		}
	}

	#[must_use]
	pub const fn uses_nix(&self) -> bool {
		matches!(self.source, Some(ShellSource::Nix(_)))
	}
}
