use std::fs;
use std::io;
use std::os::unix::fs::symlink;
use std::path::PathBuf;

use capture::{Call, Capture as _};

use super::Repository;

pub(crate) const FOLDER_LIST: [&str; 9] =
	["", "a", "a/b", "a/b/c", "d", "d/build", "e", "e e", "build"];
pub(crate) const NAME_LIST: [&str; 10] = [
	"one.rs",
	"two.md",
	"x.log",
	".swp",
	".gitignore",
	"build",
	"note",
	"secret.txt",
	"odd name",
	"\u{e9}\n",
];
pub(crate) const RULE_LIST: [&str; 10] = [
	"*.log\n",
	"build\n",
	"build/\n!keep\n",
	"*\n!*.rs\n",
	"note\n.gitignore\n",
	"/one.rs\n",
	"\n",
	"a/b/\n",
	"!x.log\n",
	"b/**\n!b/c/\n",
];

#[derive(Clone, Copy, Debug)]
pub(crate) enum RandomStep {
	Disk(DiskStep),
	Git(GitStep),
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum DiskStep {
	Break,
	EditMovedRule,
	Exclude,
	Link,
	LinkFolder,
	MakeFolder,
	Mode,
	MoveIn,
	Nest,
	Remove,
	RemoveFolder,
	Rename,
	RenameFolder,
	Unnest,
	UserExclude,
	Write,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum GitStep {
	AddAll,
	AddByForce,
	AddIntent,
	AddRule,
	AssumeUnchanged,
	Checkout,
	Commit,
	IndexVersion,
	Reset,
	SkipWorktree,
	SplitIndex,
	Trust,
	Uncache,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct RandomPlace {
	pub folder: usize,
	pub name: usize,
	pub other_folder: usize,
	pub other_name: usize,
	pub rule: usize,
}

impl RandomPlace {
	const fn folder(self) -> &'static str {
		FOLDER_LIST[self.folder]
	}

	const fn other_folder(self) -> &'static str {
		FOLDER_LIST[self.other_folder]
	}

	fn other_path(self) -> String {
		joined(self.other_folder(), NAME_LIST[self.other_name])
	}

	fn path(self) -> String {
		joined(self.folder(), NAME_LIST[self.name])
	}

	const fn rule(self) -> &'static str {
		RULE_LIST[self.rule]
	}
}

impl RandomStep {
	pub(crate) const WEIGHTED_LIST: [(usize, Self); 27] = [
		(2, Self::Git(GitStep::AddAll)),
		(1, Self::Git(GitStep::AddByForce)),
		(1, Self::Git(GitStep::AddIntent)),
		(2, Self::Git(GitStep::AddRule)),
		(1, Self::Git(GitStep::AssumeUnchanged)),
		(1, Self::Disk(DiskStep::Break)),
		(1, Self::Git(GitStep::Checkout)),
		(1, Self::Git(GitStep::Commit)),
		(1, Self::Disk(DiskStep::Exclude)),
		(1, Self::Git(GitStep::IndexVersion)),
		(1, Self::Disk(DiskStep::Link)),
		(1, Self::Disk(DiskStep::LinkFolder)),
		(1, Self::Disk(DiskStep::MakeFolder)),
		(1, Self::Disk(DiskStep::Mode)),
		(1, Self::Disk(DiskStep::Nest)),
		(5, Self::Disk(DiskStep::Remove)),
		(2, Self::Disk(DiskStep::RemoveFolder)),
		(3, Self::Disk(DiskStep::Rename)),
		(2, Self::Disk(DiskStep::RenameFolder)),
		(1, Self::Git(GitStep::Reset)),
		(1, Self::Git(GitStep::SkipWorktree)),
		(1, Self::Git(GitStep::SplitIndex)),
		(1, Self::Git(GitStep::Trust)),
		(1, Self::Git(GitStep::Uncache)),
		(3, Self::Disk(DiskStep::Unnest)),
		(1, Self::Disk(DiskStep::UserExclude)),
		(9, Self::Disk(DiskStep::Write)),
	];

	pub(crate) fn run(self, repository: &Repository, place: RandomPlace) {
		match self {
			Self::Disk(step) => step.run(repository, place),
			Self::Git(step) => step.run(repository, place),
		}
	}
}

impl GitStep {
	fn run(self, repository: &Repository, place: RandomPlace) {
		let git = |argument_list: &[&str]| {
			let call = Call::new("git", repository.root()).argument_list(argument_list);
			drop(repository.capture().run(&call));
		};
		let path = place.path();
		match self {
			Self::AddAll => git(&["add", "--all"]),
			Self::AddByForce => git(&["add", "--force", "--", &path]),
			Self::AddIntent => git(&["add", "--intent-to-add", "--", &path]),
			Self::AddRule => {
				let rule = joined(place.folder(), ".gitignore");
				drop(put(repository.path(&rule), place.rule()));
				git(&["add", "--force", "--", &rule]);
			}
			Self::AssumeUnchanged => git(&["update-index", "--assume-unchanged", "--", &path]),
			Self::Checkout => git(&["checkout", "--quiet", "--", "."]),
			Self::Commit => git(&["commit", "--quiet", "--allow-empty", "--message", "x"]),
			Self::IndexVersion => {
				let version = ["2", "3", "4"][place.rule % 3];
				git(&["update-index", "--index-version", version]);
			}
			Self::Reset => git(&["reset", "--quiet", "--hard"]),
			Self::SkipWorktree => git(&["update-index", "--skip-worktree", "--", &path]),
			Self::SplitIndex if place.rule < 3 => git(&["update-index", "--split-index"]),
			Self::SplitIndex => git(&["update-index", "--no-split-index"]),
			Self::Trust => {
				git(&["update-index", "--no-skip-worktree", "--", &path]);
				git(&["update-index", "--no-assume-unchanged", "--", &path]);
			}
			Self::Uncache => git(&["rm", "--quiet", "--force", "--cached", "--", &path]),
		}
	}
}

impl DiskStep {
	fn run(self, repository: &Repository, place: RandomPlace) {
		let path = repository.path(&place.path());
		let folder = repository.path(place.folder());
		let nested = folder.join("n");
		let moved = folder.join("moved");
		let is_root = place.folder().is_empty();
		let outcome = match self {
			Self::Break => fs::remove_file(nested.join(".git/HEAD")),
			Self::EditMovedRule if moved.is_dir() => {
				fs::write(moved.join(".gitignore"), place.rule())
			}
			Self::Exclude => fs::write(repository.path(".git/info/exclude"), place.rule()),
			Self::Link => symlink("../two.md", path),
			Self::LinkFolder if !is_root => symlink("a", folder),
			Self::MakeFolder => fs::create_dir_all(path),
			Self::Mode => {
				let mode = if place.rule < 5 { 0o755 } else { 0o644 };
				if path.is_file() && !path.is_symlink() {
					repository.set_mode(&place.path(), mode);
				}
				Ok(())
			}
			Self::MoveIn => {
				let built = repository.outside("built");
				for name in NAME_LIST {
					drop(put(built.join(name), name));
				}
				fs::write(built.join(".gitignore"), place.rule())
					.and_then(|()| fs::create_dir_all(folder))
					.and_then(|()| fs::rename(built, moved))
			}
			Self::Nest => fs::create_dir_all(&nested).and_then(|()| {
				let call = Call::new("git", &nested).argument_list(["init", "--quiet"]);
				drop(repository.capture().run(&call));
				fs::write(nested.join("in.txt"), "in")
			}),
			Self::Remove => fs::remove_file(path),
			Self::RemoveFolder if !is_root && folder.is_symlink() => fs::remove_file(folder),
			Self::RemoveFolder if !is_root => fs::remove_dir_all(folder),
			Self::Rename => fs::rename(path, repository.path(&place.other_path())),
			Self::RenameFolder if !is_root && !place.other_folder().is_empty() => {
				fs::rename(folder, repository.path(place.other_folder()))
			}
			Self::Unnest => fs::remove_dir_all(nested.join(".git")),
			Self::UserExclude => put(repository.outside("config/git/ignore"), place.rule()),
			Self::Write => put(path, &written(place)),
			Self::EditMovedRule | Self::LinkFolder | Self::RemoveFolder | Self::RenameFolder => {
				Ok(())
			}
		};
		drop(outcome);
	}
}

fn joined(folder: &str, name: &str) -> String {
	if folder.is_empty() {
		name.to_owned()
	} else {
		format!("{folder}/{name}")
	}
}

fn put(path: PathBuf, content: &str) -> io::Result<()> {
	fs::create_dir_all(path.parent().unwrap())?;
	fs::write(path, content)
}

fn written(place: RandomPlace) -> String {
	if NAME_LIST[place.name] == ".gitignore" {
		place.rule().to_owned()
	} else {
		format!("{name}{rule}\n", name = place.other_name, rule = place.rule)
	}
}
