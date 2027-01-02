use std::path::{Path, PathBuf};
use std::process;

use once::ContentHash;
use rustix::thread::gettid;

use crate::action::Action;
use crate::part_log::{CountWay, PartLog};
use crate::path_use::Moment;
use crate::watch::cut::{Cut, Division};
use crate::watch::doubt::DoubtList;
use crate::watch::finding::Finding;
use crate::watch::part_call::PartCall;
use crate::watch::partition::Partition;
use crate::watch::process_state::Underway;
use crate::{Access, Trace};

const MADE: &str = "/made";

fn call(thread: u32, line: u64, finding: Finding) -> PartCall {
	PartCall {
		finding_list: [finding].into(),
		is_repeated: false,
		line,
		one: Underway { number: 0, thread },
		start: None,
		way: CountWay::Open,
	}
}

fn listed(text: &str) -> Finding {
	Finding::Listing(MADE.as_bytes().to_vec(), ContentHash::of(text.as_bytes()))
}

fn made_is_an_input(trace: &Trace) -> bool {
	trace.access_map.get(Path::new(MADE)) == Some(&Access::Read)
}

fn noted(moment: Moment) -> Finding {
	Finding::Done(Action::note(MADE.as_bytes().to_vec(), moment, true))
}

fn thread_that_may_be_in_a_call() -> u32 {
	gettid().as_raw_nonzero().get().cast_unsigned()
}

#[test]
fn write_that_may_be_under_way_at_a_cut_hides_no_later_read() {
	let command = process::id();
	let division = Division {
		cut: Some(Cut {
			document_folder: Some(PathBuf::from("/document")),
			start_rule: None,
		}),
		mark: None,
	};
	let mut partition = Partition::new(command, &division).unwrap();
	let writer = thread_that_may_be_in_a_call();
	let document = Finding::Document(format!("{command}.json").into_bytes());
	let doubt_list = DoubtList::default();
	drop(partition.note(call(writer, 1, noted(Moment::Write)), &doubt_list));
	partition.prepare_a_cut(command);
	drop(partition.note(call(command, 2, document), &doubt_list));
	drop(partition.note(call(command, 3, noted(Moment::Read)), &doubt_list));
	let (_, part_list) = partition.into_list();
	let found_list: Vec<bool> = part_list
		.iter()
		.map(|part| made_is_an_input(&part.trace))
		.collect();
	assert_eq!(found_list, [false, true]);
}

#[test]
fn write_that_may_be_under_way_at_a_mark_hides_no_later_read() {
	let division = Division {
		cut: None,
		mark: Some(b"mark".to_vec()),
	};
	let mut partition = Partition::new(process::id(), &division).unwrap();
	let thread = thread_that_may_be_in_a_call();
	let doubt_list = DoubtList::default();
	drop(partition.note(call(thread, 1, noted(Moment::Write)), &doubt_list));
	partition.mark(2, &doubt_list);
	drop(partition.note(call(thread, 3, noted(Moment::Read)), &doubt_list));
	let (after_mark, _) = partition.into_list();
	assert!(made_is_an_input(&after_mark.unwrap()));
}

#[test]
fn every_part_keeps_the_first_listing_it_saw() {
	let command = process::id();
	let division = Division {
		cut: Some(Cut {
			document_folder: Some(PathBuf::from("/document")),
			start_rule: None,
		}),
		mark: None,
	};
	let mut partition = Partition::new(command, &division).unwrap();
	let document = Finding::Document(format!("{command}.json").into_bytes());
	let doubt_list = DoubtList::default();
	drop(partition.note(call(command, 1, listed("one")), &doubt_list));
	partition.prepare_a_cut(command);
	drop(partition.note(call(command, 2, document), &doubt_list));
	drop(partition.note(call(command, 3, listed("two")), &doubt_list));
	drop(partition.note(call(command, 4, listed("three")), &doubt_list));
	let (_, part_list) = partition.into_list();
	let found_list: Vec<ContentHash> = part_list
		.iter()
		.filter_map(|part| part.trace.first_listing_map.get(Path::new(MADE)).copied())
		.collect();
	assert_eq!(
		found_list,
		["one", "two"].map(|text| ContentHash::of(text.as_bytes()))
	);
}

#[test]
fn joined_logs_keep_the_earliest_listing() {
	for (own, other) in [((1, "one"), (2, "two")), ((2, "two"), (1, "one"))] {
		let log = |(line, text): (u64, &str)| {
			let mut log = PartLog::default();
			call(1, line, listed(text)).write(&mut log);
			log
		};
		let mut joined = log(own);
		joined.merge(log(other));
		let (trace, _) = joined.into_trace();
		assert_eq!(
			trace.first_listing_map.get(Path::new(MADE)),
			Some(&ContentHash::of(b"one"))
		);
	}
}
