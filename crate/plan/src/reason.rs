use std::fmt::{self, Display, Formatter};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Reason {
	Expired,
	FailedBefore,
	File { more: usize, path: String },
	Forced,
	Input { label: String, more: usize },
	New,
	NotStored,
	Part { more: usize, name: String },
	Unstored(String),
}

impl Display for Reason {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		match self {
			Self::Expired => f.write_str("expired"),
			Self::FailedBefore => f.write_str("failed before"),
			Self::File { more, path } => {
				write!(f, "{path} changed")?;
				write_more(f, *more)
			}
			Self::Forced => f.write_str("forced"),
			Self::Input { label, more } => {
				write!(f, "{label} changed")?;
				write_more(f, *more)
			}
			Self::New => f.write_str("new"),
			Self::NotStored => f.write_str("no stored result"),
			Self::Part { more, name } => {
				write!(f, "{name} changed")?;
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
