use std::fmt::{self, Display, Formatter};
use std::io;
use std::path::Path;

pub(crate) type Attempt<T> = Result<T, Trouble>;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Trouble {
	Disk(String),
	Plan(String),
	Program(String),
	Usage(String),
}

pub(crate) trait OnDisk<T> {
	fn at(self, action: &str, path: &Path) -> Attempt<T>;
}

impl Trouble {
	pub(crate) const fn exit(&self) -> u8 {
		match self {
			Self::Disk(_) => 74,
			Self::Plan(_) => 78,
			Self::Program(_) => 71,
			Self::Usage(_) => 64,
		}
	}
}

impl Display for Trouble {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		match self {
			Self::Disk(text) | Self::Plan(text) | Self::Program(text) | Self::Usage(text) => {
				f.write_str(text)
			}
		}
	}
}

impl<T> OnDisk<T> for io::Result<T> {
	fn at(self, action: &str, path: &Path) -> Attempt<T> {
		self.map_err(|error| {
			Trouble::Disk(format!(
				"cannot {action} {path}: {error}",
				path = path.display()
			))
		})
	}
}
