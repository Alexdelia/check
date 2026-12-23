use std::path::Path;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ShellRequest<'request> {
	pub attribute: Option<&'request str>,
	pub directory: &'request Path,
	pub key: &'request str,
	pub root: &'request Path,
	pub temporary: &'request Path,
}
