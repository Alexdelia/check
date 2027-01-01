use std::path::Path;

use setting::{ShellSetting, ShellSource};
use shell::ShellOrigin;

use crate::View;

pub(crate) const FLAKE_FILE: &str = "flake.nix";

const NIX_FILE: &str = "shell.nix";

pub(crate) fn needed_by(origin: ShellOrigin<'_>) -> String {
	match origin {
		ShellOrigin::Command(_) => "[shell] command".to_owned(),
		ShellOrigin::Flake(_) => FLAKE_FILE.to_owned(),
		ShellOrigin::NixFile(_, file) => file.display().to_string(),
	}
}

pub(crate) fn shell_origin<'setting>(
	view: &View<'_>,
	setting: &'setting ShellSetting,
) -> Option<ShellOrigin<'setting>> {
	let holds = |name: &str| view.listing.tree.contains(Path::new(name));
	Some(match setting.source.as_ref()? {
		ShellSource::Command(word_list) => ShellOrigin::Command(word_list),
		ShellSource::Nix(nix) => {
			let attribute = nix.attribute.as_deref();
			let named = nix
				.file
				.as_deref()
				.or_else(|| (!holds(FLAKE_FILE) && holds(NIX_FILE)).then_some(NIX_FILE));
			named.map_or(ShellOrigin::Flake(attribute), |name| {
				ShellOrigin::NixFile(attribute, Path::new(name))
			})
		}
	})
}
