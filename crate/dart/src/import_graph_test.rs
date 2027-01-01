use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use crate::test_support::sample::{Sample, shown};
use crate::{DiskTree, ImportGraph, PackageConfig};

#[test]
fn closure_follows_every_directive() {
	let sample = Sample::new(&[
		(
			"test/a_test.dart",
			"import 'package:app/a.dart';\nimport 'dart:io';\nimport 'help/x%20y.dart';\nimport 'package:far/far.dart';\n",
		),
		("test/help/x y.dart", ""),
		(
			"lib/a.dart",
			"export 'src/b.dart' if (dart.library.io) 'src/c.dart';\npart 'a.g.dart';\n",
		),
		("lib/a.g.dart", "part of 'a.dart';\n"),
		(
			"lib/src/b.dart",
			"import '../a.dart';\nimport 'package:near/n.dart';\n",
		),
		("lib/src/c.dart", ""),
		("lib/unused.dart", ""),
		("near/lib/n.dart", "import 'lost.dart';\n"),
		("near/lib/other.dart", ""),
	]);
	assert_eq!(
		sample.shown(),
		"lib/a.dart lib/a.g.dart lib/src/b.dart lib/src/c.dart near/lib/lost.dart near/lib/n.dart test/a_test.dart test/help/x y.dart"
	);
}

#[test]
fn part_reaches_the_library_that_owns_it() {
	let sample = Sample::new(&[
		("test/a_test.dart", "part of '../lib/a.dart';"),
		("lib/a.dart", "import 'b.dart';"),
	]);
	assert_eq!(sample.shown(), "lib/a.dart lib/b.dart test/a_test.dart");
}

#[test]
fn outside_package_that_needs_the_project_reaches_its_library() {
	let sample = Sample::new(&[
		("test/a_test.dart", "import 'package:tied/t.dart';"),
		("near/lib/n.dart", ""),
		("near/lib/src/m.dart", "import 'package:app/a.dart';"),
		("near/test/n_test.dart", ""),
		("lib/a.dart", ""),
		("lib/b.dart", ""),
	]);
	assert_eq!(
		sample.shown(),
		"lib/a.dart near/lib/n.dart near/lib/src/m.dart test/a_test.dart"
	);
}

#[test]
fn file_that_cannot_be_read_reaches_the_whole_project() {
	let file_list = [
		("test/a_test.dart", "import 'package:near/n.dart';"),
		("near/lib/n.dart", "import 'x.dart'"),
		("near/lib/x.dart", "import 'package:app/a.dart';"),
		("near/tool/y.dart", ""),
		("near/.dart_tool/z.dart", ""),
		("lib/a.dart", ""),
		("lib/b.dart", ""),
	];
	let expected =
		"lib/a.dart lib/b.dart near/lib/n.dart near/lib/x.dart near/tool/y.dart test/a_test.dart";
	let sample = Sample::new(&file_list);
	assert_eq!(sample.shown(), expected);
	sample.write("near/lib/n.dart", b"import '\xff.dart';");
	assert_eq!(sample.shown(), expected);
	sample.write("near/lib/n.dart", b"// \xff\nimport 'x.dart';");
	assert_eq!(
		sample.shown(),
		"lib/a.dart near/lib/n.dart near/lib/x.dart test/a_test.dart"
	);
}

#[test]
fn climb_out_of_a_library_ends_at_its_folder() {
	let sample = Sample::new(&[
		(
			"test/a_test.dart",
			"import 'package:app/a.dart';\nimport 'package:near/n.dart';",
		),
		(
			"lib/a.dart",
			"import '../plain.dart';\nexport 'src/deep/c.dart';",
		),
		(
			"lib/src/deep/c.dart",
			"import '../../../other/o.dart';\nimport '/top.dart';",
		),
		("near/lib/n.dart", "part '../../../q.dart';"),
	]);
	assert_eq!(
		sample.shown().split(' ').collect::<Vec<_>>(),
		[
			"/top.dart",
			"../q.dart",
			"lib/a.dart",
			"lib/other/o.dart",
			"lib/plain.dart",
			"lib/src/deep/c.dart",
			"lib/top.dart",
			"near/lib/n.dart",
			"near/lib/q.dart",
			"other/o.dart",
			"plain.dart",
			"test/a_test.dart"
		]
	);
}

#[test]
fn address_with_a_control_letter_reaches_the_whole_project() {
	let sample = Sample::new(&[
		("test/a_test.dart", "import 'x\ty.dart';"),
		("lib/b.dart", ""),
	]);
	assert_eq!(sample.shown(), "lib/b.dart test/a_test.dart");
}

#[test]
fn addresses_beside_an_odd_one_are_followed() {
	let sample = Sample::new(&[
		(
			"near/test/a_test.dart",
			"import '''\\\nc1.dart''';\nimport 'package:app/b.dart';\nimport '../../tool/t.dart';\nimport '.dart_tool/made.dart';\nimport 'package:nobody/x.dart';",
		),
		("near/test/.dart_tool/made.dart", "import '../lost.dart';"),
		("lib/b.dart", ""),
		("tool/t.dart", ""),
	]);
	let start = ["near/test/a_test.dart"];
	let whole = sample.closure_of(&start).unwrap();
	assert_eq!(
		shown(&whole),
		"lib/b.dart near/test/.dart_tool/made.dart near/test/a_test.dart near/test/lost.dart tool/t.dart"
	);
	sample.write("lib/b.dart", b"var x;");
	assert_ne!(sample.closure_of(&start).unwrap().key, whole.key);
}

#[test]
fn whole_address_of_a_file_is_the_same_file() {
	let sample = Sample::new(&[("lib/a.dart", "import '../../outside.dart';")]);
	let text = format!(
		"import 'file://{root}/lib/a.dart';",
		root = sample.root().display()
	);
	sample.write("test/a_test.dart", text.as_bytes());
	assert_eq!(
		sample.shown(),
		"../outside.dart lib/a.dart lib/outside.dart test/a_test.dart"
	);
	let start = sample.root().join("test/../test/a_test.dart");
	let whole = sample.closure_of(&[start.to_str().unwrap()]).unwrap();
	assert_eq!(whole, sample.closure());
}

#[test]
fn key_moves_with_every_file_that_is_reached() {
	let sample = Sample::new(&[
		(
			"test/a_test.dart",
			"import '../lib/a.dart';\nimport 'package:nobody/x.dart';",
		),
		("lib/a.dart", "part 'a.g.dart';"),
		("lib/other.dart", ""),
	]);
	let absent = sample.closure();
	assert_eq!(absent, sample.closure());
	sample.write("lib/other.dart", b"var x;");
	assert_eq!(absent, sample.closure());
	sample.write("lib/a.g.dart", b"");
	let empty = sample.closure();
	assert_eq!(empty.path_set, absent.path_set);
	assert_ne!(empty.key, absent.key);
	sample.write("lib/a.g.dart", b"var x;");
	assert_ne!(empty.key, sample.closure().key);
	sample.write("lib/a.g.dart", b"");
	assert_eq!(empty, sample.closure());
	sample.write(
		"test/a_test.dart",
		b"import '../lib/a.dart';\nimport 'package:nobody/y.dart';",
	);
	assert_ne!(empty.key, sample.closure().key);
}

#[test]
fn order_of_the_start_changes_nothing() {
	let sample = Sample::new(&[
		("a.dart", "import 'b.dart';"),
		("b.dart", ""),
		("c.dart", ""),
	]);
	assert_eq!(
		sample.closure_of(&["a.dart", "c.dart"]).unwrap(),
		sample.closure_of(&["c.dart", "a.dart", "c.dart"]).unwrap()
	);
}

#[test]
fn only_an_edited_file_is_read_again() {
	let sample = Sample::new(&[
		("test/a_test.dart", "import '../lib/a.dart';"),
		("lib/a.dart", "import 'b.dart';"),
		("lib/b.dart", ""),
	]);
	drop(sample.closure());
	assert_eq!(sample.read_list.take().len(), 3);
	sample.write("lib/b.dart", b"import 'c.dart';");
	assert!(sample.closure().path_set.contains(Path::new("lib/c.dart")));
	assert_eq!(sample.read_list.take(), [Path::new("lib/b.dart")]);
}

#[test]
fn broken_memory_changes_no_answer() {
	let sample = Sample::new(&[
		("test/a_test.dart", "import '../lib/a.dart';"),
		("lib/a.dart", ""),
	]);
	let whole = sample.closure();
	for value in sample.memory.value_map.borrow_mut().values_mut() {
		*value = b"[".to_vec();
	}
	assert_eq!(sample.closure(), whole);
	sample.memory.is_broken.set(true);
	assert_eq!(sample.closure(), whole);
}

#[test]
fn circles_end() {
	let sample = Sample::new(&[
		("test/a_test.dart", "import '../lib/a.dart';"),
		("lib/a.dart", "import 'a.dart';\nimport 'b.dart';"),
		("lib/b.dart", "import 'a.dart';"),
	]);
	assert_eq!(sample.shown(), "lib/a.dart lib/b.dart test/a_test.dart");
}

#[test]
fn links_without_an_end_give_up_for_the_whole_project() {
	let sample = Sample::new(&[
		("test/a_test.dart", "import '../lib/a.dart';"),
		("lib/a.dart", "import 'x/a.dart';\nimport 'y/a.dart';"),
		("lib/other.dart", ""),
		("near/lib/n.dart", ""),
	]);
	for link in ["lib/x", "lib/y"] {
		symlink("../lib", sample.root().join(link)).unwrap();
	}
	symlink("/", sample.root().join("lib/everything")).unwrap();
	let path_set = sample.closure().path_set;
	for path in ["lib/other.dart", "near/lib/n.dart"] {
		assert!(path_set.contains(Path::new(path)), "{path}");
	}
	assert!(path_set.len() < 1000, "{size}", size = path_set.len());
}

#[test]
fn package_nobody_knows_is_told_apart_from_one_outside() {
	let sample = Sample::new(&[("test/a_test.dart", "import 'package:far/x.dart';")]);
	let known = sample.closure();
	let tree = DiskTree::new(sample.root());
	let config = PackageConfig::parse(r#"{"packages": []}"#, None, Path::new(""), &[]).unwrap();
	let unknown = ImportGraph::new(&tree, &sample.memory, &config, &[])
		.closure(&[PathBuf::from("test/a_test.dart")])
		.unwrap();
	assert_eq!(unknown.path_set, known.path_set);
	assert_ne!(unknown.key, known.key);
}
