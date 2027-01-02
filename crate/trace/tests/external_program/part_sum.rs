use std::collections::BTreeSet;
use std::fmt::Debug;
use std::path::{Path, PathBuf};

use trace::{Access, Part, Trace};

struct Sum<'run> {
	document_folder: &'run Path,
	part_list: &'run [Part],
	whole: &'run Trace,
}

impl<'run> Sum<'run> {
	fn access_list(&self) -> Vec<(&'run Path, Access)> {
		self.whole
			.access_map
			.iter()
			.filter(|(path, _)| !self.is_document(path))
			.map(|(path, access)| (path.as_path(), *access))
			.collect()
	}

	fn assert_path_list<Of>(&self, what: &str, of: Of, other: &BTreeSet<&PathBuf>)
	where
		Of: Fn(&'run Trace) -> Vec<&'run PathBuf>,
	{
		let mut whole = of(self.whole);
		whole.retain(|path| !self.is_document(path) && !other.contains(path));
		assert_within(what, whole, &self.sum(of));
	}

	fn is_document(&self, path: &Path) -> bool {
		path.starts_with(self.document_folder) || path.extension().is_some_and(|end| end == "json")
	}

	fn sum<Item, Of>(&self, of: Of) -> BTreeSet<Item>
	where
		Item: Ord,
		Of: Fn(&'run Trace) -> Vec<Item>,
	{
		self.part_list
			.iter()
			.flat_map(Part::trace_list)
			.flat_map(of)
			.collect()
	}
}

fn assert_within<Item>(what: &str, whole: Vec<Item>, sum: &BTreeSet<Item>)
where
	Item: Debug + Ord,
{
	let missing_list: Vec<Item> = whole
		.into_iter()
		.filter(|item| !sum.contains(item))
		.collect();
	assert!(missing_list.is_empty(), "{what}: {missing_list:?}");
}

fn assert_told(sum: &Sum<'_>) {
	assert_within(
		"refused",
		sum.whole.refused_set.iter().collect(),
		&sum.sum(|trace| trace.refused_set.iter().collect()),
	);
	assert_within(
		"started test",
		sum.whole.test_call_list.iter().collect(),
		&sum.sum(|trace| trace.test_call_list.iter().collect()),
	);
	assert_within(
		"unseen",
		sum.whole.unseen_list.iter().collect(),
		&sum.sum(|trace| trace.unseen_list.iter().collect()),
	);
}

pub(crate) fn assert_sum(whole: &Trace, part_list: &[Part], document_folder: &Path) {
	let sum = Sum {
		document_folder,
		part_list,
		whole,
	};
	for (path, access) in sum.access_list() {
		let strongest = part_list
			.iter()
			.filter_map(|part| part.access(path))
			.reduce(Access::stronger);
		assert!(
			strongest.is_some_and(|known| known.stronger(access) == known),
			"{path}: {access:?} {strongest:?}",
			path = path.display()
		);
	}
	let nothing = BTreeSet::new();
	let written = sum.sum(|trace| trace.written_set.iter().collect());
	let used: BTreeSet<&PathBuf> = sum.sum(|trace| trace.access_map.keys().collect());
	let changed_by_another = used.intersection(&written).copied().collect();
	sum.assert_path_list("written", |one| one.written_set.iter().collect(), &nothing);
	sum.assert_path_list(
		"replaced",
		|one| one.replaced_set.iter().collect(),
		&nothing,
	);
	sum.assert_path_list("created", |one| one.created_set.iter().collect(), &written);
	sum.assert_path_list(
		"modified",
		|one| one.modified_set.iter().collect(),
		&changed_by_another,
	);
	sum.assert_path_list("seen", |one| one.first_seen_map.keys().collect(), &nothing);
	sum.assert_path_list("own", |one| one.first_own_map.keys().collect(), &nothing);
	sum.assert_path_list(
		"listed",
		|one| one.first_listing_map.keys().collect(),
		&nothing,
	);
	assert_told(&sum);
}
