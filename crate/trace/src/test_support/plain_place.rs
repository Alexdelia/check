use std::fs::{self, Metadata};
use std::io;
use std::path::Path;

use once::ContentHash;

use crate::{Access, Place, ProjectRoot, Role};

fn plain_role(root: &Path, path: &Path) -> Role {
	let name = ProjectRoot::new(root).name(path);
	if name.is_relative() {
		Role::Tree {
			id: None,
			path: name,
		}
	} else {
		Role::Environment(name)
	}
}

fn content(path: &Path, _: &Metadata) -> io::Result<String> {
	fs::read(path).map(|text| ContentHash::of(&text).to_string())
}

pub(crate) fn with_plain_place<Output>(
	root: &Path,
	act: impl FnOnce(&Place<'_>) -> Output,
) -> Output {
	let role = |path: &Path, _: Access| plain_role(root, path);
	act(&Place::new(root, &role, &content))
}
