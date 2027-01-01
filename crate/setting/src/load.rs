use std::collections::BTreeSet;
use std::io;
use std::path::Path;

use toml::de::DeTable;

use crate::entry::Entry;
use crate::merged::Merged;
use crate::project_builder::project;
use crate::project_view::ProjectView;
use crate::required_version::verify_version;
use crate::root_setting::{verify_config_place, verify_only_setting};
use crate::running_version::RUNNING_VERSION;
use crate::source::Source;
use crate::{Listing, Preset, Project, SettingError, preset_list};

const EXTEND_KEY: &str = "extend";
pub const FILE_NAME: &str = "check.toml";
const MAIN_RANK: usize = usize::MAX;

pub fn load(
	file: &Path,
	read: &dyn Fn(&Path) -> io::Result<Option<String>>,
) -> Result<Project, SettingError> {
	load_view(file, ProjectView::new(read, None))
}

pub fn load_listed(
	file: &Path,
	read: &dyn Fn(&Path) -> io::Result<Option<String>>,
	listing: &Listing<'_>,
) -> Result<Project, SettingError> {
	load_view(file, ProjectView::new(read, Some(*listing)))
}

pub fn load_view(file: &Path, view: ProjectView<'_>) -> Result<Project, SettingError> {
	load_with(file, view, preset_list())
}

pub(crate) fn load_with(
	file: &Path,
	view: ProjectView<'_>,
	preset_list: &[Preset],
) -> Result<Project, SettingError> {
	let root = main_source(file, &view)?;
	let root_table = root.document()?;
	let from_nix = view
		.nix_setting()
		.map(|setting| Source::from_nix(setting, MAIN_RANK));
	let nix_table = from_nix.as_ref().map(Source::document).transpose()?;
	let given = from_nix.as_ref().zip(nix_table.as_ref());
	if let Some(found) = given {
		verify_only_setting((&root, &root_table), found)?;
	}
	let (main, main_table) = given.unwrap_or((&root, &root_table));
	let read = extended_list(main, main_table, &view);
	verify_version(
		(main, main_table),
		read.as_deref().unwrap_or_default(),
		RUNNING_VERSION,
	)?;
	if given.is_some() {
		verify_version((&root, &root_table), &[], RUNNING_VERSION)?;
	}
	let extended = read?;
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
	merged.add(main, main_table)?;
	if given.is_some() {
		merged.add(&root, &root_table)?;
	}
	let source_list: Vec<_> = extended
		.iter()
		.chain([&root])
		.map(|source| source.path.clone())
		.collect();
	let known = view.with_setting_file_list(&source_list);
	let built = project(&merged, preset_list, known, source_list)?;
	verify_config_place(&merged, &root, given.is_some())?;
	Ok(built)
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
	view: &ProjectView<'_>,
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
			let path = element.outside_path(view)?;
			if !seen.insert(path.clone()) {
				return Err(element.error(format!(
					"file '{path}' is already part of this setting",
					path = path.display()
				)));
			}
			let text = extended_text(element, &path, view)?;
			Ok(Source::new(path, rank, text))
		})
		.collect()
}

fn extended_text(
	element: &Entry<'_>,
	path: &Path,
	view: &ProjectView<'_>,
) -> Result<String, SettingError> {
	match view.read(path) {
		Ok(Some(text)) => Ok(text),
		Ok(None) => Err(element.absent_file(path, view)),
		Err(error) => Err(element.error(format!(
			"cannot read '{path}': {error}",
			path = path.display()
		))),
	}
}

fn main_source(file: &Path, view: &ProjectView<'_>) -> Result<Source, SettingError> {
	let path = file.to_path_buf();
	match view.read(file) {
		Ok(Some(text)) => Ok(Source::new(path, MAIN_RANK, text)),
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
