use std::ffi::OsString;
use std::path::Path;
use std::time::SystemTime;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ShellOrigin<'request> {
	Command(&'request [String]),
	Flake(Option<&'request str>),
	NixFile(Option<&'request str>, &'request Path),
}

impl<'request> ShellOrigin<'request> {
	pub(crate) const fn attribute(self) -> Option<&'request str> {
		match self {
			Self::Command(_) => None,
			Self::Flake(attribute) | Self::NixFile(attribute, _) => attribute,
		}
	}

	pub(crate) const fn is_command(self) -> bool {
		matches!(self, Self::Command(_))
	}

	pub(crate) const fn is_flake(self) -> bool {
		matches!(self, Self::Flake(_))
	}
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ShellRequest<'request> {
	pub built_after: Option<SystemTime>,
	pub directory: &'request Path,
	pub given_list: &'request [(OsString, OsString)],
	pub key: &'request str,
	pub origin: ShellOrigin<'request>,
	pub program: Option<&'request Path>,
	pub root: &'request Path,
	pub temporary: &'request Path,
}
