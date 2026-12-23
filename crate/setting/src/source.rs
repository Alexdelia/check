use std::path::PathBuf;

use toml::Spanned;
use toml::de::DeTable;

use crate::SettingError;
use crate::place::Place;

#[derive(Debug)]
pub(crate) struct Source {
	pub path: PathBuf,
	pub rank: usize,
	pub text: String,
}

impl Source {
	pub(crate) fn document(&self) -> Result<DeTable<'_>, SettingError> {
		DeTable::parse(&self.text)
			.map(Spanned::into_inner)
			.map_err(|error| {
				let offset = error.span().map_or(0, |span| span.start);
				let cause = error.message().lines().collect::<Vec<_>>().join(", ");
				self.place(offset).error(format!("invalid toml: {cause}"))
			})
	}

	pub(crate) const fn place(&self, offset: usize) -> Place<'_> {
		Place {
			offset,
			source: self,
		}
	}
}
