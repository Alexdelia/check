use std::path::Path;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Place<'place> {
	pub home: &'place Path,
	pub link: &'place Path,
	pub root: &'place Path,
	pub temporary: &'place Path,
}
