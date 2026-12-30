use std::path::Path;

use crate::entry_text::entry_text;
use crate::path_text::path_text;
use crate::survey::Survey;

pub(crate) fn submodule_text(survey: &Survey<'_>, path: &Path) -> Option<String> {
	if survey.view.is_disk {
		return None;
	}
	let tree = &survey.view.listing.tree;
	let module = tree.submodule_around(path)?;
	let inner = path.strip_prefix(module).ok()?;
	Some(format!(
		"{commit} {inner}",
		commit = entry_text(tree.get(module)?),
		inner = path_text(inner)
	))
}
