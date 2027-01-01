use std::ffi::OsStr;
use std::fs::{self, Metadata};
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use super::Repository;
use crate::known_listing::known_listing;
use crate::{Git, GitError, ListingMemory, WorktreeListing};

const MOMENT_LIST: [Duration; 3] = [
	Duration::ZERO,
	Duration::from_millis(150),
	Duration::from_secs(10),
];
const PROBE: &str = "probe";

#[derive(Debug)]
pub(crate) struct KnownWorktree {
	pub folder: PathBuf,
	pub repository: Repository,
}

impl KnownWorktree {
	pub(crate) fn agree(&self, situation: &str) {
		self.agree_at(self.repository.root(), situation);
	}

	pub(crate) fn agree_after(&self, moment: Duration, situation: &str) {
		let git = self.repository.git();
		let wanted = git.worktree_tree().unwrap();
		self.agree_by(&git, &wanted, moment, situation);
		self.pass_tick();
	}

	pub(crate) fn agree_at(&self, root: &Path, situation: &str) {
		let git = Git::discover(self.repository.capture(), root)
			.unwrap()
			.unwrap();
		let wanted = git.worktree_tree().unwrap();
		for moment in MOMENT_LIST {
			self.agree_by(&git, &wanted, moment, situation);
		}
		self.pass_tick();
	}

	fn agree_by(&self, git: &Git<'_>, wanted: &WorktreeListing, moment: Duration, situation: &str) {
		let found = self.listing_by(git, moment, &|_| true);
		assert_eq!(&found, wanted, "{situation}, {moment:?} later");
	}

	fn asked(
		&self,
		git: &Git<'_>,
		now: &(dyn Fn() -> SystemTime + Sync),
		is_local: &(dyn Fn(&Path) -> bool + Sync),
	) -> Result<WorktreeListing, GitError> {
		let memory = ListingMemory {
			folder: self.folder.clone(),
			now,
			variable: &|name| self.repository.capture().variable(name),
		};
		known_listing(git, &memory, is_local)
	}

	pub(crate) fn command_list(&self, change: impl FnOnce()) -> Vec<String> {
		let git = self.repository.git();
		drop(self.settled(&git));
		self.pass_tick();
		change();
		let before = self.repository.capture().call_list().len();
		let found = self.settled(&git);
		let command_list = self
			.repository
			.capture()
			.call_list()
			.iter()
			.skip(before)
			.map(|call| {
				call.argv()
					.join(OsStr::new(" "))
					.to_string_lossy()
					.into_owned()
			})
			.collect();
		assert_eq!(found, git.worktree_tree().unwrap());
		command_list
	}

	pub(crate) fn error_text(&self, git: &Git<'_>) -> String {
		self.asked(git, &|| self.now(Duration::from_secs(10)), &|_| true)
			.unwrap_err()
			.to_string()
	}

	pub(crate) fn listing_by(
		&self,
		git: &Git<'_>,
		later: Duration,
		is_local: &(dyn Fn(&Path) -> bool + Sync),
	) -> WorktreeListing {
		self.asked(git, &|| self.now(later), is_local).unwrap()
	}

	pub(crate) fn listing_when_written(&self, git: &Git<'_>, path: &str) -> WorktreeListing {
		let written = fs::metadata(self.repository.path(path))
			.unwrap()
			.modified()
			.unwrap();
		self.asked(git, &|| written, &|_| true).unwrap()
	}

	pub(crate) fn memory(&self) -> PathBuf {
		fs::read_dir(&self.folder)
			.ok()
			.and_then(|mut entry_list| entry_list.next())
			.map_or_else(|| self.folder.join("absent"), |entry| entry.unwrap().path())
	}

	pub(crate) fn new() -> Self {
		Self::of(Repository::new())
	}

	fn now(&self, later: Duration) -> SystemTime {
		self.touched_probe()
			.modified()
			.unwrap()
			.checked_add(later)
			.unwrap()
	}

	pub(crate) fn of(repository: Repository) -> Self {
		Self {
			folder: repository.outside("cache/listing"),
			repository,
		}
	}

	fn pass_tick(&self) {
		let begun = changed(&self.touched_probe());
		while changed(&self.touched_probe()) == begun {}
	}

	pub(crate) fn settled(&self, git: &Git<'_>) -> WorktreeListing {
		self.listing_by(git, Duration::from_secs(10), &|_| true)
	}

	fn touched_probe(&self) -> Metadata {
		let place = self.repository.outside(PROBE);
		fs::write(&place, PROBE).unwrap();
		fs::metadata(place).unwrap()
	}
}

fn changed(metadata: &Metadata) -> (i64, i64) {
	(metadata.ctime(), metadata.ctime_nsec())
}
