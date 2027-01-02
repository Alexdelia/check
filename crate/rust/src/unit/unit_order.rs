use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde_json::Value;

use crate::unit::unit_place::UnitPlace;

const DEPENDENCY_KEY: &str = "deps";
const HASH_AT: usize = 3;
const METADATA_EXTENSION: &str = "rmeta";

pub(super) struct UnitOrder(BTreeMap<String, SystemTime>);

impl UnitOrder {
	pub(super) fn is_behind(&self, unit: &UnitPlace) -> bool {
		let finished = newest(unit.file_list().unwrap_or_default().iter());
		dependency_list(unit)
			.iter()
			.filter_map(|hash| self.0.get(hash))
			.any(|built| finished.is_none_or(|own| *built > own))
	}

	pub(super) fn of<'unit>(unit_list: impl Iterator<Item = &'unit UnitPlace>) -> Self {
		let mut built_map: BTreeMap<String, SystemTime> = BTreeMap::new();
		for unit in unit_list {
			if let Some((hash, built)) = unit.fingerprint_hash().zip(built(unit)) {
				let known = built_map.entry(hash).or_insert(built);
				*known = built.max(*known);
			}
		}
		Self(built_map)
	}
}

fn built(unit: &UnitPlace) -> Option<SystemTime> {
	if let Some(instruction) = unit.instruction_file() {
		return modified(&instruction);
	}
	let is_metadata = |path: &&PathBuf| path.extension() == Some(OsStr::new(METADATA_EXTENSION));
	newest(unit.output_list.iter().filter(is_metadata)).or_else(|| newest(unit.output_list.iter()))
}

fn dependency_list(unit: &UnitPlace) -> Vec<String> {
	let told: Option<Value> = unit
		.description_file()
		.and_then(|path| fs::read(path).ok())
		.and_then(|text| serde_json::from_slice(&text).ok());
	told.as_ref()
		.and_then(|value| value.get(DEPENDENCY_KEY)?.as_array())
		.into_iter()
		.flatten()
		.filter_map(|dependency| dependency.get(HASH_AT)?.as_u64())
		.map(hash_text)
		.collect()
}

fn hash_text(hash: u64) -> String {
	format!("{swapped:016x}", swapped = hash.swap_bytes())
}

fn modified(path: &Path) -> Option<SystemTime> {
	fs::metadata(path).ok()?.modified().ok()
}

fn newest<'path>(path_list: impl Iterator<Item = &'path PathBuf>) -> Option<SystemTime> {
	path_list.filter_map(|path| modified(path)).max()
}
