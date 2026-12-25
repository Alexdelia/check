use std::collections::BTreeSet;
use std::io;
use std::path::Path;

use toml::de::DeTable;

use crate::entry::Entry;
use crate::merged::Merged;
use crate::project_builder::project;
use crate::project_view::{ProjectView, Read};
use crate::source::Source;
use crate::{Listing, Preset, Project, ScanMemory, SettingError, preset_list};

const EXTEND_KEY: &str = "extend";
pub const FILE_NAME: &str = "check.toml";
const MAIN_RANK: usize = usize::MAX;

pub fn load(
	file: &Path,
	read: &dyn Fn(&Path) -> io::Result<Option<String>>,
) -> Result<Project, SettingError> {
	load_with(file, ProjectView::new(read, None), preset_list())
}

pub fn load_listed(
	file: &Path,
	read: &dyn Fn(&Path) -> io::Result<Option<String>>,
	listing: &Listing<'_>,
) -> Result<Project, SettingError> {
	load_with(file, ProjectView::new(read, Some(*listing)), preset_list())
}

pub fn load_remembered(
	file: &Path,
	read: &dyn Fn(&Path) -> io::Result<Option<String>>,
	listing: &Listing<'_>,
	memory: &dyn ScanMemory,
) -> Result<Project, SettingError> {
	let view = ProjectView::new(read, Some(*listing)).with_memory(memory);
	load_with(file, view, preset_list())
}

pub(crate) fn load_with(
	file: &Path,
	view: ProjectView<'_>,
	preset_list: &[Preset],
) -> Result<Project, SettingError> {
	let read: Read<'_> = &|path| view.read(path);
	let main = main_source(file, read)?;
	let main_table = main.document()?;
	let extended = extended_list(&main, &main_table, read)?;
	let table_list = extended
		.iter()
		.map(Source::document)
		.collect::<Result<Vec<_>, _>>()?;
	let mut merged = Merged::default();
	for (source, table) in extended.iter().zip(&table_list) {
		if let Some(entry) = extend_entry(source, table) {
			return Err(entry
				.key_error("an extended file cannot extend another one")
				.with_help(format!(
					"list every file in 'extend' of {path}",
					path = file.display()
				)));
		}
		merged.add(source, table)?;
	}
	merged.add(&main, &main_table)?;
	let source_list = extended
		.iter()
		.chain([&main])
		.map(|source| source.path.clone())
		.collect();
	project(&merged, preset_list, view, source_list)
}

fn extend_entry<'text>(
	source: &'text Source,
	table: &'text DeTable<'text>,
) -> Option<Entry<'text>> {
	Entry::list_of(source, table)
		.into_iter()
		.find(|entry| entry.key == EXTEND_KEY)
}

fn extended_list(
	main: &Source,
	table: &DeTable<'_>,
	read: Read<'_>,
) -> Result<Vec<Source>, SettingError> {
	let Some(entry) = extend_entry(main, table) else {
		return Ok(Vec::new());
	};
	let mut seen = BTreeSet::from([main.path.clone()]);
	entry
		.element_list("a list of paths")?
		.iter()
		.enumerate()
		.map(|(rank, element)| {
			let path = element.outside_path()?;
			if !seen.insert(path.clone()) {
				return Err(element.error(format!(
					"file '{path}' is already part of this setting",
					path = path.display()
				)));
			}
			let text = extended_text(element, &path, read)?;
			Ok(Source { path, rank, text })
		})
		.collect()
}

fn extended_text(element: &Entry<'_>, path: &Path, read: Read<'_>) -> Result<String, SettingError> {
	match read(path) {
		Ok(Some(text)) => Ok(text),
		Ok(None) => Err(element
			.error(format!(
				"file '{path}' does not exist",
				path = path.display()
			))
			.with_help("a path is relative to the repo root, or absolute")),
		Err(error) => Err(element.error(format!(
			"cannot read '{path}': {error}",
			path = path.display()
		))),
	}
}

fn main_source(file: &Path, read: Read<'_>) -> Result<Source, SettingError> {
	let path = file.to_path_buf();
	match read(file) {
		Ok(Some(text)) => Ok(Source {
			path,
			rank: MAIN_RANK,
			text,
		}),
		Ok(None) => Err(
			SettingError::unplaced(path, "file does not exist".to_owned())
				.with_help("write one with 'check init'"),
		),
		Err(error) => Err(SettingError::unplaced(
			path,
			format!("cannot read: {error}"),
		)),
	}
}
