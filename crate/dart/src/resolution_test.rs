use std::collections::BTreeMap;
use std::path::PathBuf;

use source::pubspec;

use crate::resolution_list;

fn shown(file_list: &[(&str, &str)]) -> Vec<String> {
	let package_map: BTreeMap<PathBuf, _> = file_list
		.iter()
		.map(|(folder, rest)| {
			(
				PathBuf::from(folder),
				pubspec(&format!("name: a\n{rest}")).unwrap(),
			)
		})
		.collect();
	resolution_list(&package_map)
		.iter()
		.map(|found| {
			format!(
				"{root}{kind}",
				kind = if found.is_flutter { " flutter" } else { "" },
				root = found.root.display()
			)
		})
		.collect()
}

#[test]
fn member_belongs_to_the_nearest_workspace_above() {
	let flutter = "resolution: workspace\ndependencies:\n  flutter:\n    sdk: flutter\n";
	assert_eq!(
		shown(&[
			("", "workspace: [a, b]\n"),
			("a", "resolution: workspace\n"),
			("a/example", ""),
			("b", "workspace: [c]\nresolution: workspace\n"),
			("b/c", flutter),
		]),
		[" flutter", "a/example"]
	);
	assert_eq!(
		shown(&[("", ""), ("x", "workspace: [y]\n"), ("x/y", flutter)]),
		["", "x flutter"]
	);
}

#[test]
fn member_without_a_workspace_stands_alone() {
	assert_eq!(
		shown(&[("", ""), ("a", "resolution: workspace\n")]),
		["", "a"]
	);
}
