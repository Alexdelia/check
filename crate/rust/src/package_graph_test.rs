use std::collections::BTreeSet;
use std::path::Path;

use crate::PackageGraph;

const FILE_LIST: [(&str, &str); 4] = [
	(
		"Cargo.toml",
		"[workspace]\nmembers = [\"a\", \"b\", \"c\"]\n[workspace.dependencies]\nc = { path = \"c\" }\nserde = \"1\"\n",
	),
	(
		"a/Cargo.toml",
		"[package]\nname = \"a\"\n[dependencies]\nserde.workspace = true\n[target.'cfg(unix)'.dev-dependencies]\nb = { path = \"../b\" }\n",
	),
	(
		"b/Cargo.toml",
		"[package]\nname = \"b\"\n[build-dependencies]\nc.workspace = true\n",
	),
	("c/Cargo.toml", "[package]\nname = \"c\"\n"),
];

fn graph(file_list: &[(&str, &str)]) -> Option<PackageGraph> {
	PackageGraph::read(
		file_list.iter().map(|(path, _)| Path::new(*path)),
		&|path| {
			file_list
				.iter()
				.find(|(known, _)| Path::new(known) == path)
				.map(|(_, text)| (*text).to_owned())
		},
	)
}

#[test]
fn package_reaches_what_its_path_dependencies_need() {
	let graph = graph(&FILE_LIST).unwrap();
	assert_eq!(
		graph.owner(Path::new("b/src/deep/x.rs")),
		Some(Path::new("b"))
	);
	assert_eq!(graph.owner(Path::new("x.rs")), None);
	for (from, expected) in [
		("a", vec!["a", "b", "c"]),
		("b", vec!["b", "c"]),
		("c", vec!["c"]),
	] {
		let expected_set: BTreeSet<&Path> = expected.into_iter().map(Path::new).collect();
		assert_eq!(graph.reached_set(Path::new(from)), expected_set, "{from}");
	}
}

#[test]
fn manifest_that_does_not_say_what_it_needs_gives_no_graph() {
	for text in [
		"[package]\nname = \"a\"\n[patch.crates-io]\nserde = { path = \"serde\" }\n",
		"[package]\nname = \"a\"\n[dependencies]\nlost.workspace = true\n",
		"not toml",
	] {
		assert_eq!(graph(&[("Cargo.toml", text)]), None, "{text}");
	}
}
