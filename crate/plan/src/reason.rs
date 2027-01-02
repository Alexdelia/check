use std::fmt::{self, Display, Formatter};

use crate::OnlySeen;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Reason {
	Expired,
	FailedBefore,
	File { more: usize, path: String },
	Forced,
	Gone { more: usize, path: String },
	Input { label: String, more: usize },
	New,
	NewFile { more: usize, path: String },
	NotStored,
	OnlySeen(OnlySeen),
	Part { more: usize, name: String },
	Repository { cause: Option<String>, more: usize },
	Unstored(String),
}

impl Reason {
	#[must_use]
	pub fn way_out(&self) -> Option<&str> {
		if let Self::OnlySeen(seen) = self {
			seen.way_out.as_deref()
		} else {
			None
		}
	}
}

impl Display for Reason {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		match self {
			Self::Expired => f.write_str("expired"),
			Self::FailedBefore => f.write_str("failed before"),
			Self::File { more, path } => {
				write!(f, "changed {path}")?;
				write_more(f, *more)
			}
			Self::Forced => f.write_str("forced"),
			Self::Gone { more, path } => {
				write!(f, "{path} is gone")?;
				write_more(f, *more)
			}
			Self::Input { label, more } => {
				write!(f, "{label} changed")?;
				write_more(f, *more)
			}
			Self::New => f.write_str("new"),
			Self::NewFile { more, path } => {
				write!(f, "{path} is new")?;
				write_more(f, *more)
			}
			Self::NotStored => f.write_str("no stored result"),
			Self::OnlySeen(seen) => Display::fmt(seen, f),
			Self::Part { more, name } => {
				write!(f, "{name} changed")?;
				write_more(f, *more)
			}
			Self::Repository { cause, more } => {
				f.write_str("state of git changed")?;
				if let Some(path) = cause {
					write!(f, ": {path}")?;
				}
				write_more(f, *more)
			}
			Self::Unstored(cause) => f.write_str(cause),
		}
	}
}

fn write_more(formatter: &mut Formatter<'_>, more: usize) -> fmt::Result {
	if more == 0 {
		Ok(())
	} else {
		write!(formatter, " +{more}")
	}
}
