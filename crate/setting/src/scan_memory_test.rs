use std::cell::{Cell, RefCell};
use std::path::Path;

use crate::named_path::SourceScan;
use crate::scan_memory::{answer, remembered_scan, scan};
use crate::{FILE_NAME, Listing, ProjectView, ScanMemory, ScanQuestion, load_listed, load_view};

const PATH_LIST: [&str; 3] = ["a/README.md", "a/doc/en.md", "a/src/lib.rs"];
const SOURCE: &str =
	"/// ```\n/// a();\n/// ```\ninclude_str!(\"../README.md\")\nformat!(\"doc/{name}\")";

#[derive(Default)]
struct OneAnswer {
	kept: RefCell<Option<Vec<u8>>>,
}

impl ScanMemory for OneAnswer {
	fn keep(&self, _question: &ScanQuestion<'_>, answer: &[u8]) {
		drop(self.kept.replace(Some(answer.to_vec())));
	}

	fn recall(&self, _question: &ScanQuestion<'_>) -> Option<Vec<u8>> {
		self.kept.borrow().clone()
	}
}

fn scanned(memory: &OneAnswer, source: Option<&str>) -> (SourceScan, usize) {
	let path_list = PATH_LIST.map(Path::new);
	let read_count = Cell::new(0_usize);
	let read_list = |wanted_list: &[&Path]| {
		read_count.set(read_count.get().saturating_add(wanted_list.len()));
		wanted_list
			.iter()
			.map(|_| source.map(|text| text.as_bytes().to_vec()))
			.collect()
	};
	let listing = Listing {
		path_list: &path_list,
		read_list: &read_list,
	};
	let found = remembered_scan(&listing, Some(memory), &path_list, false);
	(found, read_count.get())
}

#[test]
fn known_answer_is_the_same_and_reads_nothing() {
	let memory = OneAnswer::default();
	let (first, first_count) = scanned(&memory, Some(SOURCE));
	let (second, second_count) = scanned(&memory, Some(SOURCE));

	assert_eq!([first_count, second_count], [1, 0]);
	assert_eq!(first.named_list.len(), 3);
	assert_eq!(second.named_list, first.named_list);
	assert_eq!(first.sign_list.len(), 1);
	assert_eq!(second.sign_list, first.sign_list);
}

#[test]
fn scan_with_a_source_that_was_not_read_is_never_kept() {
	let memory = OneAnswer::default();
	drop(scanned(&memory, None));

	assert!(memory.kept.borrow().is_none());
	assert_eq!(scanned(&memory, Some(SOURCE)).0.named_list.len(), 3);
}

#[test]
fn setting_is_the_same_with_and_without_a_memory() {
	let file_list = [
		(FILE_NAME, "preset = [\"clippy\"]\n"),
		("Cargo.toml", "[package]\nname = \"a\"\n"),
		("doc/note.md", ""),
		("src/lib.rs", "include_str!(\"../doc/note.md\")"),
	];
	let path_list = file_list.map(|(name, _)| Path::new(name));
	let text = |path: &Path| {
		file_list
			.iter()
			.find(|(name, _)| Path::new(name) == path)
			.map(|&(_, text)| text.to_owned())
	};
	let read_list = |wanted_list: &[&Path]| {
		wanted_list
			.iter()
			.map(|path| text(path).map(String::into_bytes))
			.collect()
	};
	let listing = Listing {
		path_list: &path_list,
		read_list: &read_list,
	};
	let file = Path::new(FILE_NAME);
	let read = |path: &Path| Ok(text(path));
	let memory = OneAnswer::default();
	let plain = load_listed(file, &read, &listing).unwrap();

	for _ in 0_u32..2 {
		let view = ProjectView::new(&read, Some(listing)).with_memory(&memory);
		let known = load_view(file, view).unwrap();
		assert_eq!(
			format!("{list:?}", list = known.check_list),
			format!("{list:?}", list = plain.check_list)
		);
	}
	assert!(memory.kept.borrow().is_some());
}

#[test]
fn answer_that_is_cut_or_changed_is_refused() {
	let whole = answer(&scanned(&OneAnswer::default(), Some(SOURCE)).0);

	assert!(scan(&whole).is_some());
	assert!(scan(&[]).is_none());
	assert!(scan(&[2]).is_none());
	assert!(scan(whole.split_last().unwrap().1).is_none());
}
