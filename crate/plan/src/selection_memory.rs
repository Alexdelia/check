use std::collections::BTreeMap;
use std::iter;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use once::{Key, KeyEncoder};
use setting::{FileRule, PartialExclude};
use tree::{KeptReader, KeptWriter};

use crate::part_draft::FORMAT_VERSION;
use crate::script_choice::is_candidate;
use crate::survey::SurveyedFile;
use crate::unit_key::kind_number;

const FORMAT: &str = concat!("check selection 2 ", env!("CARGO_PKG_VERSION"));
const LISTING_DOMAIN: &str = "check selection listing";
const NEWEST_COUNT: usize = 16;
const RULE_DOMAIN: &str = "check selection rule";

#[derive(Clone, Copy, Debug)]
pub(crate) enum Chosen<'rule> {
	First,
	Input,
	Outside(&'rule PartialExclude),
	Unit(&'rule PartialExclude),
	Unknown(&'rule PartialExclude),
}

#[derive(Debug, Default)]
struct Known {
	is_new: bool,
	position_map: BTreeMap<String, Vec<usize>>,
}

#[derive(Debug)]
pub(crate) struct SelectionMemory {
	known: Mutex<Known>,
	place: PathBuf,
}

impl SelectionMemory {
	pub(crate) fn keep(&self) {
		let known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
		if !known.is_new {
			return;
		}
		let mut writer = KeptWriter::new(FORMAT);
		writer.push_count(known.position_map.len());
		for (name, position_list) in &known.position_map {
			writer.push_bytes(name.as_bytes());
			push_position_list(&mut writer, position_list);
		}
		drop(known);
		let _: Option<()> = writer.keep_among(&self.place, NEWEST_COUNT).ok();
	}

	pub(crate) fn of(folder: &Path, file_list: &[SurveyedFile<'_>]) -> Self {
		let place = folder.join(listing_key(file_list).to_string());
		let known = Known {
			is_new: false,
			position_map: read(&place, file_list.len()).unwrap_or_default(),
		};
		Self {
			known: Mutex::new(known),
			place,
		}
	}

	pub(crate) fn position_list(
		&self,
		chosen: Chosen<'_>,
		rule: &FileRule,
		selected: impl FnOnce() -> Vec<usize>,
	) -> Vec<usize> {
		if searches_regex(chosen, rule) {
			return selected();
		}
		let name = rule_key(chosen, rule).to_string();
		let found = self
			.known
			.lock()
			.unwrap_or_else(PoisonError::into_inner)
			.position_map
			.get(&name)
			.cloned();
		if let Some(position_list) = found {
			return position_list;
		}
		let position_list = selected();
		let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
		known.is_new = true;
		drop(known.position_map.insert(name, position_list.clone()));
		drop(known);
		position_list
	}
}

fn layer_iter(rule: &FileRule) -> impl Iterator<Item = &FileRule> {
	iter::successors(Some(rule), |layer| layer.addition.as_deref())
}

fn listing_key(file_list: &[SurveyedFile<'_>]) -> Key {
	let mut encoder = KeyEncoder::new(LISTING_DOMAIN, FORMAT_VERSION);
	for file in file_list {
		encoder.push_byte_list(file.path.as_os_str().as_bytes());
		encoder.push_count(kind_number(file.entry.kind));
		if is_candidate(file) {
			encoder.push_byte_list(file.entry.id.as_bytes());
		}
	}
	encoder.key()
}

fn push_position_list(writer: &mut KeptWriter, position_list: &[usize]) {
	writer.push_count(position_list.len());
	let mut next = 0;
	for position in position_list {
		writer.push_count(position.saturating_sub(next));
		next = position.saturating_add(1);
	}
}

fn push_text_list(encoder: &mut KeyEncoder, text_list: &[String]) {
	encoder.push_count(text_list.len());
	for text in text_list {
		encoder.push_text(text);
	}
}

fn push_path_list<'path>(
	encoder: &mut KeyEncoder,
	path_list: impl ExactSizeIterator<Item = &'path PathBuf>,
) {
	encoder.push_count(path_list.len());
	for path in path_list {
		encoder.push_byte_list(path.as_os_str().as_bytes());
	}
}

fn read(place: &Path, count: usize) -> Option<BTreeMap<String, Vec<usize>>> {
	KeptReader::open(place, FORMAT)?
		.list(|item| {
			let name = String::from_utf8(item.bytes()?.to_vec()).ok()?;
			Some((name, read_position_list(item, count)?))
		})
		.map(BTreeMap::from_iter)
}

fn read_position_list(reader: &mut KeptReader, count: usize) -> Option<Vec<usize>> {
	let mut next = 0_usize;
	reader.list(|item| {
		let position = next.checked_add(usize::try_from(item.number()?).ok()?)?;
		next = position.checked_add(1)?;
		(position < count).then_some(position)
	})
}

fn rule_key(chosen: Chosen<'_>, rule: &FileRule) -> Key {
	let mut encoder = KeyEncoder::new(RULE_DOMAIN, FORMAT_VERSION);
	match chosen {
		Chosen::First => encoder.push_text("first"),
		Chosen::Input => encoder.push_text("input"),
		Chosen::Outside(exclude) | Chosen::Unit(exclude) | Chosen::Unknown(exclude) => {
			encoder.push_text(match chosen {
				Chosen::Outside(_) => "outside",
				Chosen::Unknown(_) => "unknown",
				Chosen::First | Chosen::Input | Chosen::Unit(_) => "unit",
			});
			push_text_list(&mut encoder, &exclude.pattern_list);
		}
	}
	for layer in layer_iter(rule) {
		push_text_list(&mut encoder, &layer.pattern_list);
		push_text_list(&mut encoder, &layer.shebang_list);
		encoder.push_count(usize::from(layer.rewrites));
		encoder.push_count(usize::from(layer.script_folder.is_some()));
		push_text_list(&mut encoder, &layer.global_exclude.pattern_list);
		encoder.push_count(layer.partial_exclude_list.len());
		for partial in &layer.partial_exclude_list {
			push_text_list(&mut encoder, &partial.pattern_list);
		}
		push_path_list(&mut encoder, layer.setting_file_set.iter());
		encoder.push_count(usize::from(layer.path_set.is_some()));
		if let Some(path_set) = &layer.path_set {
			push_path_list(&mut encoder, path_set.iter());
		}
	}
	encoder.key()
}

fn searches_regex(chosen: Chosen<'_>, rule: &FileRule) -> bool {
	let is_excluded_by_regex = match chosen {
		Chosen::First | Chosen::Input => false,
		Chosen::Outside(exclude) | Chosen::Unit(exclude) | Chosen::Unknown(exclude) => {
			!exclude.regex_list.is_empty()
		}
	};
	is_excluded_by_regex || layer_iter(rule).any(|layer| layer.regex_iter().next().is_some())
}
