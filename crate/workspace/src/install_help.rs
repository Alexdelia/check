use std::path::Path;

use crate::nix_store::is_in_store;
use crate::shown_word::shown_word;

pub(crate) fn install_help(path: &Path) -> String {
	if is_in_store(path) {
		return "keep the settings in a file of the repository: the git hooks cannot name one of the nix store"
			.to_owned();
	}
	format!(
		"check hook install --config {word}",
		word = shown_word(path)
	)
}
