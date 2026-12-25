use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::CoverageCount;

#[derive(Debug, Deserialize)]
pub(crate) struct CoverageExport {
	pub data: Vec<CoverageData>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct CoverageData {
	pub files: Vec<CoverageFile>,
	#[serde(default)]
	pub functions: Vec<CoverageFunction>,
	pub totals: CoverageTotal,
}

#[derive(Debug, Deserialize)]
pub(crate) struct CoverageFile {
	pub filename: PathBuf,
}

#[derive(Debug, Deserialize)]
pub(crate) struct CoverageFunction {
	pub filenames: Vec<PathBuf>,
	pub regions: Vec<Region>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub(crate) struct CoverageTotal {
	pub functions: TotalCount,
	pub lines: TotalCount,
	pub regions: TotalCount,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub(crate) struct TotalCount {
	pub count: u64,
	pub covered: u64,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(from = "(u32, u32, u32, u32, u64, usize, usize, u32)")]
pub(crate) struct Region {
	pub count: u64,
	pub end: Position,
	pub file: usize,
	pub kind: u32,
	pub start: Position,
}

#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub(crate) struct Position(u32, u32);

impl CoverageFunction {
	pub(crate) fn code_region_list(&self) -> impl Iterator<Item = &Region> {
		self.regions.iter().filter(|region| region.kind == 0)
	}

	pub(crate) fn path(&self) -> Option<&Path> {
		let main = self.regions.first()?.file;
		self.filenames.get(main).map(PathBuf::as_path)
	}

	pub(crate) fn start(&self) -> Option<Position> {
		self.regions.first().map(|region| region.start)
	}
}

impl Position {
	pub(crate) const fn column(self) -> u32 {
		self.1
	}

	pub(crate) const fn line(self) -> u32 {
		self.0
	}
}

impl From<(u32, u32, u32, u32, u64, usize, usize, u32)> for Region {
	fn from(
		(start_line, start_column, end_line, end_column, count, file, _, kind): (
			u32,
			u32,
			u32,
			u32,
			u64,
			usize,
			usize,
			u32,
		),
	) -> Self {
		Self {
			count,
			end: Position(end_line, end_column),
			file,
			kind,
			start: Position(start_line, start_column),
		}
	}
}

impl From<TotalCount> for CoverageCount {
	fn from(total: TotalCount) -> Self {
		Self {
			covered: total.covered,
			total: total.count,
		}
	}
}
