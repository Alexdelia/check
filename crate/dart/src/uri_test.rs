use std::path::{Path, PathBuf};

use crate::uri::{Uri, joined};

#[test]
fn address_names_a_place() {
	let package = |name: &str, path: &str| Uri::Package {
		name: name.to_owned(),
		path: PathBuf::from(path),
	};
	for (text, expected) in [
		("a/b.dart", Uri::Path(PathBuf::from("a/b.dart"))),
		("a%20b.dart?x#y", Uri::Path(PathBuf::from("a b.dart"))),
		("..\\a\\b.dart", Uri::Path(PathBuf::from("../a/b.dart"))),
		("a%5Cb.dart", Uri::Path(PathBuf::from("a\\b.dart"))),
		("a%zz%2", Uri::Path(PathBuf::from("a%zz%2"))),
		("/a.dart", Uri::Path(PathBuf::from("/a.dart"))),
		(
			"file:///a/b%C3%A9.dart",
			Uri::Path(PathBuf::from("/a/b\u{e9}.dart")),
		),
		("file:/a.dart", Uri::Path(PathBuf::from("/a.dart"))),
		(
			"FILE://localhost/a.dart",
			Uri::Path(PathBuf::from("/a.dart")),
		),
		("file:a.dart", Uri::Unknown),
		("dart:io", Uri::Sdk),
		("package:a/b/c.dart", package("a", "b/c.dart")),
		("package:a\\b\\c.dart", package("a", "b/c.dart")),
		("package:a/x/../c.dart", package("a", "c.dart")),
		("package:a/%2e%2e/b/c.dart", package("b", "c.dart")),
		("package:../a", Uri::Unknown),
		("package:", Uri::Unknown),
		("http://a/b.dart", Uri::Unknown),
		("//a/b.dart", Uri::Unknown),
	] {
		assert_eq!(Uri::parse(text), expected, "{text}");
	}
}

#[test]
fn relative_path_is_joined_by_its_text() {
	for (folder, path, expected) in [
		("a/b", "../c.dart", "a/c.dart"),
		("a", "../../c.dart", "../c.dart"),
		("", "./c.dart", "c.dart"),
		("a", "/c.dart", "/c.dart"),
		("/a", "../../../c.dart", "/c.dart"),
		("..", "../c", "../../c"),
	] {
		assert_eq!(
			joined(Path::new(folder), Path::new(path)),
			Path::new(expected),
			"{folder} {path}"
		);
	}
}
