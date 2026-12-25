use std::fs;
use std::path::Path;

use tempfile::TempDir;

use crate::BuiltUnitSet;

fn write(root: &Path, name: &str) {
	let path = root.join(name);
	fs::create_dir_all(path.parent().unwrap()).unwrap();
	fs::write(path, "").unwrap();
}

#[test]
fn only_the_units_that_cargo_named_are_of_this_build() {
	let folder = TempDir::new().unwrap();
	let root = folder.path();
	for name in [
		"one/out/one.d",
		"one/out/libone.rmeta",
		"two/out/two.d",
		"two/out/libtwo.rmeta",
		"deps/old-1.d",
		"deps/libold-1.rmeta",
	] {
		write(root, name);
	}
	let stdout = r#"{"reason":"compiler-artifact","package_id":"one","target":{"kind":["lib"],"src_path":"/one/lib.rs"},"filenames":["ROOT/one/out/libone.rmeta","ROOT/deps/libold-1.rmeta"]}
{"reason":"build-script-executed","package_id":"one","out_dir":"ROOT/script/out"}
"#
	.replace("ROOT", &root.to_string_lossy());
	let known = BuiltUnitSet::of(stdout.as_bytes()).unwrap();
	assert!(known.built(&root.join("one/out/one.d")));
	assert!(known.built(&root.join("deps/old-1.d")));
	assert!(!known.built(&root.join("two/out/two.d")));
	assert!(known.ran(&root.join("script")));
	assert!(!known.ran(&root.join("other")));
}

#[test]
fn build_that_names_nothing_tells_nothing() {
	assert_eq!(BuiltUnitSet::of(b"running 1 test\n"), None);
}

#[test]
fn units_of_every_step_are_added() {
	let folder = TempDir::new().unwrap();
	let root = folder.path();
	write(root, "a.d");
	write(root, "a.rlib");
	let text = |name: &str| {
		format!(
			"{{\"reason\":\"compiler-artifact\",\"package_id\":\"x\",\"target\":{{\"kind\":[],\"src_path\":\"/x\"}},\"filenames\":[\"{place}\"]}}",
			place = root.join(name).display()
		)
	};
	let mut known = BuiltUnitSet::of(text("b.rlib").as_bytes()).unwrap();
	assert!(!known.built(&root.join("a.d")));
	known.add(BuiltUnitSet::of(text("a.rlib").as_bytes()).unwrap());
	assert!(known.built(&root.join("a.d")));
}
