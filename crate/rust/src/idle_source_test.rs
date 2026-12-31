use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use tempfile::TempDir;

use crate::BuiltTree;

const BUILT_LIST: [&str; 4] = [
	"a/src/lib.rs",
	"a/src/used.rs",
	"a/tests/one.rs",
	"a/tests/many/main.rs",
];

fn idle_list(library: &str, file_list: &[(&str, &str)]) -> Vec<String> {
	let folder = TempDir::new().unwrap();
	let mut input_set = BTreeSet::new();
	let known_list = BUILT_LIST
		.iter()
		.map(|name| (*name, if *name == "a/src/lib.rs" { library } else { "" }));
	for (name, text) in known_list.chain(file_list.iter().copied()) {
		let path = folder.path().join(name);
		fs::create_dir_all(path.parent().unwrap()).unwrap();
		fs::write(path, text).unwrap();
		let _: bool = input_set.insert(PathBuf::from(name));
	}
	BuiltTree {
		built_set: &BUILT_LIST.iter().map(PathBuf::from).collect(),
		input_set: &input_set,
		package_list: &["a".into(), "a/fixture/b".into(), "fuzz".into()],
		root: folder.path(),
	}
	.idle_set()
	.iter()
	.map(|path| path.display().to_string())
	.collect()
}

#[test]
fn file_without_a_module_line_or_behind_a_feature_is_idle() {
	let library = "#[cfg(feature = \"extra\")]\nmod gated;\n#[cfg(feature = \"extra\")]\n#[cfg_attr(test, allow(dead_code))]\n#[path = \"other.rs\"]\nmod moved;";

	assert_eq!(
		idle_list(
			library,
			&[
				("a/src/forgotten.rs", ""),
				("a/src/gated.rs", "mod inner;"),
				("a/src/gated/inner.rs", ""),
				("a/src/other.rs", ""),
				("a/tests/many/lost.rs", ""),
				("a/tests/two.rs", ""),
			]
		),
		[
			"a/src/forgotten.rs",
			"a/src/gated/inner.rs",
			"a/src/gated.rs",
			"a/src/other.rs",
			"a/tests/many/lost.rs",
			"a/tests/two.rs",
		]
	);
}

#[test]
fn file_of_another_platform_is_explained_with_its_modules() {
	let library = "#[cfg(windows)]\nmod other;\n#[cfg(error_generic_member_access)]\nmod newer;\n#[cfg_attr(target_os = \"macos\", path = \"mac.rs\")]\nmod used;\ncfg_if! { if #[cfg(unix)] { mod used; } else { mod rest; } }";

	assert_eq!(
		idle_list(
			library,
			&[
				("a/src/mac.rs", ""),
				("a/src/newer.rs", ""),
				("a/src/other/deep.rs", ""),
				("a/src/other/mod.rs", "mod deep;"),
				("a/src/rest.rs", ""),
			]
		),
		[""; 0]
	);
}

#[test]
fn file_that_no_built_target_owns_is_not_judged() {
	assert_eq!(
		idle_list(
			"#[cfg(feature = \"extra\")]\nconst A: u8 = include!(\"part.rs\");",
			&[
				("a/benches/speed.rs", ""),
				("a/build.rs", ""),
				("a/examples/show.rs", ""),
				("a/fixture/b/src/lib.rs", ""),
				("a/src/part.rs", ""),
				("a/template/x.rs", ""),
				("a/tests/ui/fail.rs", ""),
				("fuzz/src/lib.rs", ""),
			]
		),
		[""; 0]
	);
}

#[test]
fn module_behind_a_macro_is_left_alone_with_all_below_it() {
	let library = "macro_rules! cfg_windows { ($($item:item)*) => { $(#[cfg(windows)] $item)* } }\ncfg_windows! { mod win; }\ncfg_net_windows! { pub mod windows; }";

	assert_eq!(
		idle_list(
			library,
			&[
				("a/src/forgotten.rs", ""),
				("a/src/win.rs", "mod deep;"),
				("a/src/win/deep.rs", ""),
				("a/src/windows/mod.rs", ""),
			]
		),
		["a/src/forgotten.rs"]
	);
}

#[test]
fn module_whose_name_is_given_to_a_macro_is_left_alone() {
	let library = "macro_rules! platform { ($m:ident, $o:literal) => { #[cfg(target_os = $o)] mod $m; } }\nplatform!(macos, \"macos\");";

	assert_eq!(
		idle_list(
			library,
			&[("a/src/forgotten.rs", ""), ("a/src/macos.rs", "")]
		),
		["a/src/forgotten.rs"]
	);
}

#[test]
fn module_of_a_file_for_another_platform_is_left_alone_with_all_below_it() {
	let file_list = [
		("a/src/used.rs", "#![cfg(windows)]\nmod deep;"),
		("a/src/used/deep.rs", "mod deeper;"),
		("a/src/used/deep/deeper.rs", ""),
	];
	assert_eq!(idle_list("mod used;", &file_list), [""; 0]);
	assert_eq!(
		idle_list("#![cfg(windows)]\nmod handle;", &[("a/src/handle.rs", "")]),
		[""; 0]
	);
	assert_eq!(
		idle_list(
			"#![cfg_attr(docsrs, feature(doc_cfg))]\n#![cfg(feature = \"extra\")]\nmod handle;",
			&[("a/src/handle.rs", "")]
		),
		["a/src/handle.rs"]
	);
}
