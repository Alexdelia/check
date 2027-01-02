use std::path::Path;

use tree::Tree;

pub(crate) fn unkeyed_message(path: &Path, tree: &Tree) -> String {
	let shown = path.display();
	let cause = if path.is_absolute() {
		format!("{shown} is outside of the repository and the build reads it")
	} else if tree.contains(path) {
		format!("{shown} is no input of the check and the build reads it")
	} else {
		format!("git ignores {shown}, which the build reads")
	};
	format!("{cause}: result not stored")
}
