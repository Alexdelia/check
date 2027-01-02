use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use trace::{Access, Part, Place, RecordedInput, Trace, Unseen};

use crate::unit::unit_place::{Layout, UnitPlace};

const CARGO: &str = "cargo";
const CRATE_NAME: &str = "--crate-name";
const FILE_NAME: &str = "extra-filename=-";
const OUTPUT_FOLDER: &str = "--out-dir";
const SCRIPT_START: &str = "build";

pub(super) struct ProcessPart<'run> {
	argument_list: Vec<String>,
	part_list: Vec<&'run Part>,
}

impl ProcessPart<'_> {
	fn argument_after(&self, name: &str) -> Option<&str> {
		self.argument_list
			.iter()
			.zip(self.argument_list.iter().skip(1))
			.find(|(known, _)| *known == name)
			.map(|(_, value)| value.as_str())
	}

	fn built(&self, unit: &UnitPlace) -> bool {
		if let Some(name) = unit.document_name() {
			return self.argument_after(CRATE_NAME) == Some(&name) && self.unit_hash().is_none();
		}
		match unit.layout {
			Layout::New => self
				.argument_after(OUTPUT_FOLDER)
				.is_some_and(|folder| Path::new(folder).starts_with(&unit.own_folder)),
			Layout::Old => self.unit_hash() == Some(&unit.hash),
		}
	}

	fn counted(&self, trace: &Trace) -> Trace {
		let mut counted = trace.clone();
		if self.is_cargo() {
			counted.unseen_list.retain(|unseen| {
				let Unseen::Repository(path) = unseen else {
					return true;
				};
				let _: Option<Access> = counted.access_map.remove(path);
				false
			});
		}
		counted
	}

	fn has_run(&self, unit: &UnitPlace) -> bool {
		let Some(program) = self.argument_list.first().map(Path::new) else {
			return false;
		};
		let is_script = program.file_name().is_some_and(|name| {
			name.to_string_lossy()
				.replace('_', "-")
				.starts_with("build-script-")
		});
		let Some(build_folder) = unit
			.own_folder
			.ancestors()
			.find(|folder| folder.file_name().is_some_and(|name| name == SCRIPT_START))
		else {
			return false;
		};
		let owner = program
			.strip_prefix(build_folder)
			.ok()
			.and_then(|inside| inside.iter().next())
			.map(|name| name.to_string_lossy().into_owned());
		is_script
			&& owner.is_some_and(|name| {
				name == unit.package
					|| name
						.rsplit_once('-')
						.is_some_and(|(package, _)| package == unit.package)
			})
	}

	pub(super) fn input(&self, place: &Place<'_>) -> Option<RecordedInput> {
		self.part_list
			.iter()
			.map(|part| {
				let trace = self.counted(&part.trace);
				(trace.unseen_list.is_empty() && trace.refused_set.is_empty())
					.then(|| RecordedInput::new(&trace, place).ok())?
			})
			.collect::<Option<Vec<_>>>()?
			.into_iter()
			.try_fold(None, |known: Option<RecordedInput>, next| {
				Some(Some(match known {
					Some(before) => before.joined(next)?,
					None => next,
				}))
			})?
	}

	fn is_cargo(&self) -> bool {
		self.argument_list
			.first()
			.is_some_and(|program| Path::new(program).file_name() == Some(OsStr::new(CARGO)))
	}

	pub(super) fn is_of(&self, unit: &UnitPlace) -> bool {
		if unit.is_script_run() {
			self.has_run(unit)
		} else {
			self.built(unit)
		}
	}

	fn unit_hash(&self) -> Option<&str> {
		self.argument_list
			.iter()
			.find_map(|word| word.strip_prefix(FILE_NAME))
	}
}

pub(super) fn process_list(part_list: &[Part]) -> Vec<ProcessPart<'_>> {
	let mut process_map: BTreeMap<u32, ProcessPart<'_>> = BTreeMap::new();
	for part in part_list {
		let process = process_map
			.entry(part.process)
			.or_insert_with(|| ProcessPart {
				argument_list: Vec::new(),
				part_list: Vec::new(),
			});
		process.argument_list = part.argument_list.iter().map(text).collect();
		process.part_list.push(part);
	}
	process_map.into_values().collect()
}

fn text(word: &OsString) -> String {
	word.to_string_lossy().into_owned()
}

#[must_use]
pub fn is_compile(argument_list: &[OsString], target_dir: &Path) -> bool {
	let is_script = argument_list.first().is_some_and(|program| {
		let path = PathBuf::from(program);
		path.starts_with(target_dir)
			&& path
				.file_name()
				.is_some_and(|name| name.to_string_lossy().starts_with(SCRIPT_START))
	});
	is_script || argument_list.iter().any(|word| word == CRATE_NAME)
}
