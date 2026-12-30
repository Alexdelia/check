use std::path::PathBuf;

use tree::{Entry, EntryKind, ObjectFormat, ObjectId, Tree};
use workspace::{Target, Workspace};

use crate::test_support::bench::Bench;
use crate::test_support::outcome::{outcome_list, ready};

const FILE_LIST: [(&str, &str); 1] = [("a.txt", "a")];

fn with_submodule(bench: &Bench, commit: &str) -> Workspace {
	let mut workspace = bench.workspace();
	let module = Entry {
		id: ObjectId::of_blob(ObjectFormat::Sha1, commit.as_bytes()),
		kind: EntryKind::Submodule,
	};
	let entry_list = workspace
		.listing
		.tree
		.iter()
		.map(|(path, entry)| (path.to_path_buf(), *entry))
		.chain([(PathBuf::from("sub"), module)])
		.collect();
	workspace.listing.tree = Tree::from_entry_list(entry_list);
	workspace
}

#[test]
fn file_of_a_submodule_counts_as_the_recorded_commit_in_a_commit() {
	for setting in [
		"[check.typos]\nfile = [\"*.txt\"]\nconfig = \"sub/t.toml\"\n",
		"[check.typos]\ncommand = [\"x\"]\nfile = [\"*.txt\"]\ninput = [\"sub/t.toml\"]\n",
	] {
		let mut bench = Bench::new(setting, &FILE_LIST);
		bench.ignore("sub/t.toml", "1");
		let identity = |place: &Bench, commit: &str| {
			let plan = place.plan_of(&with_submodule(place, commit)).unwrap();
			ready(&plan, "typos").identity
		};

		let on_disk = identity(&bench, "first");
		bench.target = Target::Index(None);
		let recorded = identity(&bench, "first");
		bench.disk.write("sub/t.toml", "2");
		assert_eq!(identity(&bench, "first"), recorded, "{setting}");
		assert_ne!(identity(&bench, "second"), recorded, "{setting}");
		bench.target = Target::Worktree;
		assert_ne!(identity(&bench, "first"), on_disk, "{setting}");
	}
}

#[test]
fn commit_does_not_miss_a_configuration_read_from_a_submodule_on_the_disk() {
	let setting = "[check.typos]\nfile = [\"*.txt\"]\nconfig = \"sub/t.toml\"\n";
	let mut bench = Bench::new(setting, &FILE_LIST);
	bench.ignore("sub/t.toml", "1");
	let first = with_submodule(&bench, "first");
	bench.as_base();
	if let Some(base) = &mut bench.base {
		base.tree = first.listing.tree;
	}
	let plan = bench.plan_of(&with_submodule(&bench, "first")).unwrap();
	ready(&plan, "typos")
		.outside
		.begin(&bench.store, bench.now)
		.unwrap();

	bench.target = Target::Index(None);

	let judged = bench.plan_of(&with_submodule(&bench, "first")).unwrap();
	assert_eq!(outcome_list(&judged), ["typos skipped Untouched"]);
}
