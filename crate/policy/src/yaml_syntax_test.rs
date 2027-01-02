use crate::Policy::Syntax;
use crate::test_support::{assert_accepted, report};

#[test]
fn yaml_that_tools_take_passes() {
	assert_accepted(
		&Syntax,
		"a.yaml",
		&[
			"",
			"# a\n",
			"a: 1\n---\na: 2\n...\n",
			"a: !Ref b\nc: !!python/name:d.e ''\n",
			"a: &b {c: 1}\nd:\n  <<: *b\n  c: 2\n",
			"a: |\n  b: 1\n  b: 2\n",
			"a: [\n  1,\n]\n",
			"a: [1,\n2\n]\n",
		],
	);
}

#[test]
fn a_yaml_error_has_its_place() {
	assert_eq!(
		report(&Syntax, "a.yml", "a: 1\nb:\n  c: 1\n  c: 2\n"),
		["4:3: the key `c` stands in line 3 already"]
	);
	for content in ["a: [1\nb: 2\n", "a: b: c\n", "a: *b\n", "a: 'b\n"] {
		assert_eq!(report(&Syntax, "a.yml", content).len(), 1, "{content}");
	}
}

#[test]
fn a_document_is_known_by_its_name() {
	for (path, content) in [
		("Cargo.lock", "a ="),
		("b/uv.lock", "a ="),
		("Pipfile", "a ="),
		("Pipfile.lock", "{"),
		("flake.lock", "{"),
		("a.ipynb", "{"),
		("a.geojson", "{"),
		(".clang-format", "a: ["),
		(".yamllint", "a: ["),
		("CITATION.cff", "a: ["),
	] {
		assert_eq!(report(&Syntax, path, content).len(), 1, "{path}");
	}
	assert_accepted(&Syntax, "yarn.lock", &["a: ["]);
}
