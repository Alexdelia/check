use std::fs::{self, File};
use std::ops::Range;
use std::os::unix::fs::MetadataExt as _;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::test_support::{KnownWorktree, file};
use crate::{Entry, ObjectId};

const CHANGE_TIME_OF_THE_FIRST_ENTRY: Range<usize> = 12..20;
const SIZE_OF_THE_FIRST_ENTRY: Range<usize> = 48..52;

fn listed(known: &KnownWorktree, path: &str) -> Entry {
	let listing = known.settled(&known.repository.git());
	*listing.tree.get(Path::new(path)).unwrap()
}

fn patched_index(known: &KnownWorktree, place: Range<usize>, byte_list: &[u8]) {
	let index = known.repository.path(".git/index");
	let mut content = fs::read(&index).unwrap();
	content[place].copy_from_slice(byte_list);
	fs::write(index, content).unwrap();
}

fn set_time(known: &KnownWorktree, path: &str, modified: SystemTime) {
	File::options()
		.write(true)
		.open(known.repository.path(path))
		.unwrap()
		.set_modified(modified)
		.unwrap();
}

fn write_with_old_time(known: &KnownWorktree, content: &str) {
	known.repository.write("a", content);
	set_time(known, "a", UNIX_EPOCH);
}

#[test]
fn edit_with_the_old_time_in_the_tick_of_the_index_is_seen() {
	let known = KnownWorktree::new();
	write_with_old_time(&known, "old");
	known.repository.run(&["add", "a"]);
	write_with_old_time(&known, "new");
	let metadata = fs::metadata(known.repository.path("a")).unwrap();
	let time = [metadata.ctime(), metadata.ctime_nsec()]
		.map(|number| u32::try_from(number).unwrap().to_be_bytes());
	patched_index(&known, CHANGE_TIME_OF_THE_FIRST_ENTRY, &time.concat());
	for round in ["asked", "remembered"] {
		assert_eq!(listed(&known, "a"), file("new"), "{round}");
	}
}

#[test]
fn emptied_file_beside_an_entry_with_size_0_is_seen() {
	let known = KnownWorktree::new();
	known.repository.write("a", "");
	known.repository.run(&["add", "a"]);
	let id = known.repository.answer(&["hash-object", "-w", ".git/HEAD"]);
	known.repository.run(&["update-index", "--refresh"]);
	let index = fs::read(known.repository.path(".git/index")).unwrap();
	let empty = file("").id;
	let start = index
		.windows(empty.as_bytes().len())
		.position(|found| found == empty.as_bytes())
		.unwrap();
	let other = ObjectId::parse(id.as_bytes()).unwrap();
	let place = start..start + other.as_bytes().len();
	assert_eq!(index[SIZE_OF_THE_FIRST_ENTRY], [0; 4]);
	patched_index(&known, place, other.as_bytes());
	let later = fs::metadata(known.repository.path("a"))
		.unwrap()
		.modified()
		.unwrap()
		.checked_add(Duration::from_secs(5))
		.unwrap();
	set_time(&known, ".git/index", later);
	for round in ["asked", "remembered", "remembered again"] {
		assert_eq!(listed(&known, "a"), file(""), "{round}");
	}
}

#[test]
fn edit_an_index_written_with_another_worktree_hides_from_git_is_seen() {
	let known = KnownWorktree::new();
	let repository = &known.repository;
	repository.write("a", "1");
	repository.write("b", "1");
	repository.run(&["add", "--all"]);
	known.agree("clean");
	repository.write("a", "2");
	let private = repository.outside("private");
	fs::create_dir_all(&private).unwrap();
	fs::write(private.join("b"), "repaired").unwrap();
	let option = format!("--work-tree={place}", place = private.display());
	repository.run(&[&option, "add", "b"]);
	for round in ["asked", "remembered"] {
		assert_eq!(listed(&known, "a"), file("2"), "{round}");
		assert_eq!(listed(&known, "b"), file("1"), "{round}");
	}
}
