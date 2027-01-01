use std::cell::{Cell, RefCell};
use std::path::Path;

use crate::outline_memory::outline_list;
use crate::{Listing, ScanMemory, ScanQuestion, SourceQuestion};

const PATH_LIST: [&str; 2] = ["a.rs", "b.rs"];

#[derive(Default)]
struct EachAnswer {
	keep_count: Cell<usize>,
	kept: RefCell<Vec<Option<Vec<u8>>>>,
}

impl ScanMemory for EachAnswer {
	fn keep(&self, _question: &ScanQuestion<'_>, _answer: &[u8]) {}

	fn keep_each(&self, _question: &SourceQuestion<'_>, answer_list: &[Option<Vec<u8>>]) {
		self.keep_count.set(self.keep_count.get().saturating_add(1));
		drop(self.kept.replace(answer_list.to_vec()));
	}

	fn recall(&self, _question: &ScanQuestion<'_>) -> Option<Vec<u8>> {
		None
	}

	fn recall_each(&self, _question: &SourceQuestion<'_>) -> Vec<Option<Vec<u8>>> {
		self.kept.borrow().clone()
	}
}

fn outlined_with(
	memory: &EachAnswer,
	unread: &str,
	is_link: impl Fn(&Path) -> bool,
) -> (Vec<Option<String>>, usize) {
	let path_list = PATH_LIST.map(Path::new);
	let read_count = Cell::new(0_usize);
	let read_list = |wanted_list: &[&Path]| {
		read_count.set(read_count.get().saturating_add(wanted_list.len()));
		wanted_list
			.iter()
			.map(|path| {
				let name = path.file_stem()?.to_str()?;
				(name != unread).then(|| format!("mod {name};").into_bytes())
			})
			.collect()
	};
	let listing = Listing {
		path_list: &path_list,
		read_list: &read_list,
	};
	let name_list = outline_list(&listing, Some(memory), &path_list, is_link)
		.into_iter()
		.map(|outline| Some(outline?.item_list.first()?.name.clone()))
		.collect();
	(name_list, read_count.get())
}

fn outlined(memory: &EachAnswer, unread: &str) -> (Vec<Option<String>>, usize) {
	outlined_with(memory, unread, |_| false)
}

fn whole() -> Vec<Option<String>> {
	["a", "b"].map(|name| Some(name.to_owned())).to_vec()
}

#[test]
fn only_a_source_nobody_knows_is_read() {
	let memory = EachAnswer::default();
	assert_eq!(outlined(&memory, ""), (whole(), 2));
	assert_eq!(outlined(&memory, ""), (whole(), 0));
	memory.kept.borrow_mut()[1] = Some(b"{".to_vec());
	assert_eq!(outlined(&memory, ""), (whole(), 1));
}

#[test]
fn source_that_was_not_read_is_asked_again() {
	let memory = EachAnswer::default();
	assert_eq!(
		outlined(&memory, "b"),
		(vec![Some("a".to_owned()), None], 2)
	);
	assert_eq!(outlined(&memory, ""), (whole(), 1));
}

#[test]
fn link_or_unread_source_does_not_write_the_memory_again() {
	let memory = EachAnswer::default();
	let partial = vec![Some("a".to_owned()), None];
	let is_link = |path: &Path| path == Path::new("b.rs");
	assert_eq!(outlined_with(&memory, "", is_link), (partial.clone(), 1));
	assert_eq!(outlined_with(&memory, "", is_link), (partial.clone(), 0));
	assert_eq!(memory.keep_count.get(), 1);
	assert_eq!(outlined(&memory, "b"), (partial, 1));
	assert_eq!(memory.keep_count.get(), 1);
}
