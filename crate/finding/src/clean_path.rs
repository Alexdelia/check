use std::path::{Component, Path, PathBuf};

pub(crate) fn clean_path(path: &Path) -> PathBuf {
	let mut clean = PathBuf::new();
	for component in path.components() {
		match component {
			Component::CurDir => {}
			Component::ParentDir => step_up(&mut clean),
			Component::Normal(_) | Component::Prefix(_) | Component::RootDir => {
				clean.push(component);
			}
		}
	}
	if clean.as_os_str().is_empty() {
		clean.push(Component::CurDir);
	}
	clean
}

fn step_up(clean: &mut PathBuf) {
	match clean.components().next_back() {
		Some(Component::Normal(_)) => {
			*clean = clean.parent().map_or_else(PathBuf::new, Path::to_path_buf);
		}
		Some(Component::RootDir | Component::Prefix(_)) => {}
		Some(Component::CurDir | Component::ParentDir) | None => clean.push(Component::ParentDir),
	}
}
