use std::path::Path;

use crate::repository_part::RepositoryPart;

#[test]
fn every_name_of_a_repository_has_its_part() {
	let loose = format!("objects/ab/{rest}", rest = "1f".repeat(19));
	let long = format!("objects/ab/{rest}", rest = "1f".repeat(31));
	for (name, part) in [
		("", RepositoryPart::Other),
		("HEAD", RepositoryPart::Other),
		("MERGE_HEAD", RepositoryPart::Other),
		("config", RepositoryPart::Other),
		("info/exclude", RepositoryPart::Other),
		("modules/sub/index", RepositoryPart::Other),
		("packed-refs", RepositoryPart::Other),
		("pyvenv.cfg", RepositoryPart::Other),
		("refs/heads/index", RepositoryPart::Other),
		("refs/heads/a/objects/b", RepositoryPart::Other),
		("reftable/tables.list", RepositoryPart::Other),
		("index", RepositoryPart::Index),
		("sharedindex.1f", RepositoryPart::Index),
		("index.lock", RepositoryPart::Passing),
		("sharedindex.1f.lock", RepositoryPart::Passing),
		("refs/heads/main.lock", RepositoryPart::Passing),
		("ORIG_HEAD", RepositoryPart::Passing),
		(loose.as_str(), RepositoryPart::LooseObject),
		(long.as_str(), RepositoryPart::LooseObject),
		("objects", RepositoryPart::Object),
		("objects/ab", RepositoryPart::Object),
		("objects/ab/short", RepositoryPart::Object),
		("objects/info/commit-graph", RepositoryPart::Object),
		("objects/pack/pack-1f.idx", RepositoryPart::Object),
	] {
		assert_eq!(RepositoryPart::of(Path::new(name)), part, "{name}");
	}
}
