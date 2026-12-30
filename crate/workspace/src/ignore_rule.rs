use std::path::Path;

use crate::View;

pub(crate) fn is_ignored_by_name(view: &View<'_>, path: &Path) -> bool {
	let (Some(git), Some(name)) = (view.git, path.to_str()) else {
		return false;
	};
	view.is_ignored(path).unwrap_or(false)
		&& git
			.call(&["check-ignore", "--verbose", "--", &format!("./{name}")])
			.is_ok_and(|captured| names_the_file(&captured.text(), path))
}

pub(crate) fn names_the_file(rule: &str, path: &Path) -> bool {
	let pattern = rule.split('\t').next().unwrap_or_default();
	pattern
		.rsplit([':', '/'])
		.next()
		.is_some_and(|last| path.file_name().is_some_and(|name| name == last))
}
