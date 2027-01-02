use std::path::Path;

use crate::test_support::Sandbox;
use crate::{Access, Judged, JudgedKind, JudgedTree, Place, RecordedInput};

fn difference(
	sandbox: &Sandbox,
	recorded: &RecordedInput,
	judged: &dyn Fn(&Path, Access) -> Judged,
) -> Option<String> {
	sandbox
		.with_place(|place| {
			recorded.difference(&Place {
				judged: Some(JudgedTree(judged)),
				..*place
			})
		})
		.unwrap()
		.map(|path| path.display().to_string())
}

#[test]
fn judged_content_counts_and_not_the_one_on_the_disk() {
	let mut sandbox = Sandbox::new();
	sandbox.write("a", "1");
	sandbox.track("a", "one");
	let recorded = sandbox.record(&[("a", Access::Read)]);
	sandbox.track("a", "two");
	let file = |id: &'static str, is_executable: bool| {
		move |_: &Path, _: Access| Judged::File {
			id: id.to_owned(),
			is_executable,
		}
	};
	assert_eq!(difference(&sandbox, &recorded, &file("one", false)), None);
	for judged in [file("two", false), file("one", true)] {
		assert!(difference(&sandbox, &recorded, &judged).is_some());
	}
	assert!(difference(&sandbox, &recorded, &|_, _| Judged::Absent).is_some());
	assert!(difference(&sandbox, &recorded, &|_, _| Judged::AsFound).is_some());
}

#[test]
fn listing_holds_when_the_names_the_project_knows_are_the_same() {
	let sandbox = Sandbox::new();
	sandbox.write("d/a", "1");
	sandbox.folder("d/b");
	let recorded = sandbox.record(&[("d", Access::List)]);
	let folder = |name_list: &[(&str, JudgedKind)]| {
		let entry_list: Vec<_> = name_list
			.iter()
			.map(|(name, kind)| ((*name).into(), *kind))
			.collect();
		move |_: &Path, _: Access| Judged::Folder(entry_list.clone())
	};
	let same = folder(&[("a", JudgedKind::File), ("b", JudgedKind::Folder)]);
	assert_eq!(difference(&sandbox, &recorded, &same), None);
	for other in [
		folder(&[("a", JudgedKind::File)]),
		folder(&[("a", JudgedKind::Link), ("b", JudgedKind::Folder)]),
	] {
		assert_eq!(
			difference(&sandbox, &recorded, &other).as_deref(),
			Some("d")
		);
	}
}
