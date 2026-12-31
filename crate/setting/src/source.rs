use std::cell::OnceCell;
use std::iter;
use std::path::PathBuf;

use toml::Spanned;
use toml::de::DeTable;

use crate::place::Place;
use crate::{NixSetting, SettingError};

#[derive(Debug)]
pub(crate) struct Source {
	pub is_from_nix: bool,
	pub line_start_list: OnceCell<Vec<usize>>,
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

	pub(crate) fn from_nix(setting: &NixSetting, rank: usize) -> Self {
		Self {
			is_from_nix: true,
			..Self::new(setting.path.clone(), rank, setting.text.clone())
		}
	}

	fn line_start_list(&self) -> &[usize] {
		self.line_start_list.get_or_init(|| {
			let after_end = self
				.text
				.match_indices('\n')
				.map(|(end, _)| end.saturating_add(1));
			iter::once(0).chain(after_end).collect()
		})
	}

	pub(crate) const fn new(path: PathBuf, rank: usize, text: String) -> Self {
		Self {
			is_from_nix: false,
			line_start_list: OnceCell::new(),
			path,
			rank,
			text,
		}
	}

	pub(crate) const fn place(&self, offset: usize) -> Place<'_> {
		Place {
			offset,
			source: self,
		}
	}

	pub(crate) fn position(&self, offset: usize) -> (u32, u32) {
		let line_start_list = self.line_start_list();
		let line = line_start_list.partition_point(|&start| start <= offset);
		let start = line_start_list
			.get(line.saturating_sub(1))
			.copied()
			.unwrap_or_default();
		let before = self.text.get(start..offset).unwrap_or_default();
		(
			counted(line),
			counted(before.chars().count().saturating_add(1)),
		)
	}
}

fn counted(count: usize) -> u32 {
	u32::try_from(count).unwrap_or(u32::MAX)
}
