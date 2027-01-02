use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use tempfile::TempDir;
use tree::Stamp;

use crate::{Access, Annex, ProjectRoot, Trace};

fn annex() -> Annex {
	Annex {
		above_list: vec![
			("/c/up/up".into(), "/w".into()),
			("/c/up".into(), "/".into()),
		],
		folder_list: vec![".venv".into()],
		moved_list: vec![("/c/up/up/tree/.venv".into(), "/w/p/.venv".into())],
		origin: "/w/p".into(),
		place: "/c/up/up/tree".into(),
	}
}

#[test]
fn environment_of_a_copy_has_the_name_and_the_path_of_the_worktree() {
	let root = ProjectRoot::new(Path::new("/c/up/up/tree")).with_annex(annex());
	for place in ["/c/up/up/tree/.venv/a", "/w/p/.venv/a"] {
		assert_eq!(root.name(Path::new(place)), Path::new(".venv/a"));
	}
	assert_eq!(root.name(Path::new("/w/p/a")), Path::new("/w/p/a"));
	assert_eq!(root.path(Path::new(".venv/a")), Path::new("/w/p/.venv/a"));
	assert_eq!(root.path(Path::new("a")), Path::new("/c/up/up/tree/a"));
}

#[test]
fn what_lies_above_a_copy_is_what_lies_above_the_worktree() {
	let annex = annex();
	let origin = |path: &str, access: Access| annex.origin_of(Path::new(path), access);
	let moved = |path: &str| Some(PathBuf::from(path));
	assert_eq!(origin("/c/up/up/a", Access::Absent), moved("/w/a"));
	assert_eq!(origin("/c/up/a", Access::Read), moved("/a"));
	assert_eq!(origin("/c/up/up/tree/a", Access::Read), None);
	assert_eq!(origin("/c/up/up", Access::Stat), None);
	assert_eq!(origin("/c/up/up/a", Access::List), None);
	assert_eq!(origin("/c/a", Access::Read), None);
}

#[test]
fn stamp_of_a_copied_file_is_not_the_one_of_its_origin() {
	let folder = TempDir::new().unwrap();
	let top = folder.path().canonicalize().unwrap();
	let place = top.join("copy");
	let origin = top.join("worktree");
	for name in [
		"copy/.venv/cfg",
		"worktree/.venv/cfg",
		"worktree/.venv/lib/a",
	] {
		fs::create_dir_all(top.join(name).parent().unwrap()).unwrap();
		fs::write(top.join(name), "1").unwrap();
	}
	symlink(origin.join(".venv/lib"), place.join(".venv/lib")).unwrap();
	let annex = Annex {
		moved_list: vec![(place.join(".venv"), origin.join(".venv"))],
		origin: origin.clone(),
		place: place.clone(),
		..Annex::default()
	};
	let stamp = Stamp::of(&fs::metadata(&place).unwrap());
	let name_list = [".venv/cfg", ".venv/lib/a"];
	let trace = Trace {
		access_map: name_list
			.map(|name| (place.join(name), Access::Read))
			.into(),
		first_seen_map: name_list.map(|name| (place.join(name), stamp)).into(),
		..Trace::default()
	};
	let annexed = trace.annexed(&annex);
	assert_eq!(
		annexed.access_map.keys().collect::<Vec<_>>(),
		[&origin.join(".venv/cfg"), &origin.join(".venv/lib/a")]
	);
	assert_eq!(
		annexed.first_seen_map.keys().collect::<Vec<_>>(),
		[&origin.join(".venv/lib/a")]
	);
}
