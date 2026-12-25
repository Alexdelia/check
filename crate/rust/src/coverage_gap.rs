use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use crate::coverage_export::{CoverageData, CoverageFunction, Position, Region};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Gap {
	pub end: Position,
	pub function: Position,
	pub is_shared: bool,
	pub is_whole_function: bool,
	pub path: PathBuf,
	pub start: Position,
}

type FunctionMap<'data> = BTreeMap<(&'data Path, Position), Vec<&'data CoverageFunction>>;

impl Gap {
	fn touches(&self, next: &Self) -> bool {
		self.path == next.path
			&& self.function == next.function
			&& self.is_shared == next.is_shared
			&& next.start.line() <= self.end.line().saturating_add(1)
	}
}

pub(crate) fn gap_list(data: &CoverageData) -> Vec<Gap> {
	let counted_set: HashSet<&Path> = data
		.files
		.iter()
		.map(|file| file.filename.as_path())
		.collect();
	let mut function_map = FunctionMap::new();
	for function in &data.functions {
		if let Some((path, start)) = function.path().zip(function.start())
			&& counted_set.contains(path)
		{
			function_map
				.entry((path, start))
				.or_default()
				.push(function);
		}
	}
	let mut gap_list: Vec<Gap> = function_map
		.iter()
		.flat_map(|(&(path, start), instance_list)| function_gap_list(path, start, instance_list))
		.collect();
	gap_list.sort_by(|left, right| (&left.path, left.start).cmp(&(&right.path, right.start)));
	grouped(gap_list)
}

fn covered_count(function: &CoverageFunction) -> usize {
	function
		.code_region_list()
		.filter(|region| region.count > 0)
		.count()
}

fn function_gap_list(
	path: &Path,
	start: Position,
	instance_list: &[&CoverageFunction],
) -> Vec<Gap> {
	let Some(best) = instance_list
		.iter()
		.max_by_key(|function| covered_count(function))
	else {
		return Vec::new();
	};
	let covered_set: HashSet<(Position, Position)> = instance_list
		.iter()
		.flat_map(|function| function.code_region_list())
		.filter(|region| region.count > 0)
		.map(span)
		.collect();
	let is_whole_function = covered_set.is_empty();
	best.code_region_list()
		.filter(|region| region.count == 0)
		.map(|region| Gap {
			end: region.end,
			function: start,
			is_shared: covered_set.contains(&span(region)),
			is_whole_function,
			path: path.to_path_buf(),
			start: region.start,
		})
		.collect()
}

fn grouped(gap_list: Vec<Gap>) -> Vec<Gap> {
	let mut group_list: Vec<Gap> = Vec::new();
	for gap in gap_list {
		match group_list.last_mut() {
			Some(last) if last.touches(&gap) => last.end = last.end.max(gap.end),
			_ => group_list.push(gap),
		}
	}
	group_list
}

const fn span(region: &Region) -> (Position, Position) {
	(region.start, region.end)
}
