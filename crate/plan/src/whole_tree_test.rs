use trace::{Access, Trace};
use tree::{Entry, EntryKind, Tree};

use crate::recorded_test::{LATER, bench, keep_with, trace_of};
use crate::test_support::bench::Bench;
use crate::whole_tree::with_whole_tree;
use crate::{RecordEnd, RecordedOutcome};

fn keep_whole(bench: &Bench, trace: &Trace) -> RecordEnd {
	keep_with(bench, trace, LATER, RecordedOutcome::Passed, true)
}

fn kept() -> Bench {
	let bench = bench();
	bench.disk.write("folder/d.txt", "d");
	bench.disk.link("link", "a.txt");
	bench.disk.link("lost", "nowhere");
	bench.disk.link("way", "folder");
	let trace = trace_of(&bench, &[("a.txt", Access::Stat)]);
	assert_eq!(keep_whole(&bench, &trace), RecordEnd::Kept);
	assert_eq!(bench.outcome(), ["a passed 1"]);
	bench
}

#[test]
fn every_file_of_the_repository_counts_when_the_trace_may_lack_some() {
	let change_list: [fn(&Bench); 5] = [
		|bench| bench.disk.write("b.txt", "2"),
		|bench| bench.disk.write("folder/d.txt", "2"),
		|bench| bench.disk.write("folder/new.txt", ""),
		|bench| bench.disk.remove("c.txt"),
		|bench| bench.disk.link("lost", "a.txt"),
	];
	for change in change_list {
		let bench = kept();
		change(&bench);
		assert!(bench.outcome()[0].starts_with("a run project"));
	}
}

#[test]
fn files_of_a_submodule_are_not_known() {
	let bench = bench();
	let mut listing = bench.listing();
	let (_, file) = listing.tree.iter().next().unwrap();
	let submodule = Entry {
		kind: EntryKind::Submodule,
		..*file
	};
	listing.tree = Tree::from_entry_list(vec![("module".into(), submodule)]);
	assert_eq!(
		with_whole_tree(&Trace::default(), &bench.view(&listing)),
		Err("what it reads in the submodule module is not known".to_owned())
	);
}
