#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Follow {
	Always,
	Never,
	Unless { argument: usize, bit: u64 },
	When { argument: usize, bit: u64 },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Place {
	pub folder: Option<usize>,
	pub path: usize,
}

impl Follow {
	#[must_use]
	pub fn is_wanted(self, argument_list: &[u64; 6]) -> bool {
		let has = |argument: usize, bit: u64| {
			argument_list
				.get(argument)
				.is_some_and(|value| value & bit != 0)
		};
		match self {
			Self::Always => true,
			Self::Never => false,
			Self::Unless { argument, bit } => !has(argument, bit),
			Self::When { argument, bit } => has(argument, bit),
		}
	}
}

pub(crate) const fn at(folder: usize, path: usize) -> Place {
	Place {
		folder: Some(folder),
		path,
	}
}

pub(crate) const fn here(path: usize) -> Place {
	Place { folder: None, path }
}
