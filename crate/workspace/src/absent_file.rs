use std::path::Path;

use setting::AbsentFile;

use crate::View;
use crate::project_path::project_path;
use crate::shown_word::shown_word;

const GIT_LINK: &str = ".git";

pub(crate) fn absent_file(view: &View<'_>, path: &Path) -> Option<AbsentFile> {
	let inner = project_path(Path::new(""), path)?;
	absent_in_submodule(view, &inner).or_else(|| absent_in_commit(view, &inner))
}

pub(crate) fn absent_in_submodule(view: &View<'_>, path: &Path) -> Option<AbsentFile> {
	let module = view.listing.tree.submodule_around(path)?;
	let word = shown_word(module);
	let folder = view.worktree.join(module);
	if !folder.join(GIT_LINK).exists() {
		return Some(AbsentFile {
			help: format!("git submodule update --init {word}"),
			message: format!(
				"the submodule {module} is not checked out",
				module = module.display()
			),
		});
	}
	is_on_disk(view, path).then(|| AbsentFile {
		help: format!("commit it in {word}, then git add {word}"),
		message: format!(
			"{path} is not in the commit recorded for the submodule {module}",
			module = module.display(),
			path = path.display()
		),
	})
}

fn absent_in_commit(view: &View<'_>, path: &Path) -> Option<AbsentFile> {
	if !is_on_disk(view, path) {
		return None;
	}
	let shown = path.display();
	Some(if is_added(view, path) {
		AbsentFile {
			help: "a commit is judged with the files it holds".to_owned(),
			message: format!("{shown} is not in the commit"),
		}
	} else {
		AbsentFile {
			help: format!("git add {word}", word = shown_word(path)),
			message: format!("{shown} is not added to git"),
		}
	})
}

fn is_added(view: &View<'_>, path: &Path) -> bool {
	view.git
		.and_then(|git| git.index_tree(None).ok())
		.is_some_and(|tree| tree.contains(path))
}

fn is_on_disk(view: &View<'_>, path: &Path) -> bool {
	view.worktree.join(path).is_file()
}
