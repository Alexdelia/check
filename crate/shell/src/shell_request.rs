use std::path::Path;
use std::time::SystemTime;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ShellRequest<'request> {
	pub attribute: Option<&'request str>,
	pub built_after: Option<SystemTime>,
	pub directory: &'request Path,
	pub key: &'request str,
	pub root: &'request Path,
	pub temporary: &'request Path,
}
