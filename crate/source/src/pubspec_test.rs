use std::collections::BTreeSet;

use crate::pubspec;

fn shown(text: &str) -> String {
	pubspec(text).map_or_else(
		|| "unreadable".to_owned(),
		|found| {
			let list = |set: &BTreeSet<String>| set.iter().cloned().collect::<Vec<_>>().join(",");
			let mut shown = format!(
				"{name}: {dependency} / {development}",
				dependency = list(&found.dependency_set),
				development = list(&found.development_set),
				name = found.name
			);
			for (is_so, word) in [
				(found.is_flutter, " flutter"),
				(found.is_member, " member"),
				(found.is_workspace, " workspace"),
			] {
				if is_so {
					shown.push_str(word);
				}
			}
			shown
		},
	)
}

#[test]
fn package_file_is_read() {
	for (text, expected) in [
		("name: a", "a:  / "),
		(
			"name: 'a' # x\r\ndependencies:\r\n  b: ^1.0.0\r\n",
			"a: b / ",
		),
		(
			"# x\n---\nname: \"a\"\ndescription: >-\n  name: no\n  dependencies: no\ndependencies:\n  flutter:\n    sdk: flutter\n  # c: 1\n  b:\n    path: ../b\n    version: 1\n\ndev_dependencies:\n  test: any\nflutter:\n  assets:\n    - x\n",
			"a: b,flutter / test flutter",
		),
		(
			"name: a\ndev_dependencies:\n    flutter_test: {sdk: flutter}\n",
			"a:  / flutter_test flutter",
		),
		(
			"name: a\ndependencies: {b: ^1, 'c': {path: ../c},\n  d: any} # x\ndev_dependencies: {}\n",
			"a: b,c,d / ",
		),
		("name: a\nresolution: workspace\n", "a:  /  member"),
		("name: a\nworkspace:\n- b\n- c\n", "a:  /  workspace"),
		("name: a\nworkspace: [b, c]\n", "a:  /  workspace"),
		(
			"name: a\nenvironment:\n  flutter: '>=3'\n  sdk: flutter\n",
			"a:  / ",
		),
		(
			"name: a\ndependencies:\n  b: any\n  sdk: flutter\n",
			"a: b,sdk / ",
		),
		("version: 1\n", "unreadable"),
		("", "unreadable"),
	] {
		assert_eq!(shown(text), expected, "{text}");
	}
}

#[test]
fn hostile_text_ends() {
	for part in ["{", "a: {", "'", "a: [\n", "name: a\n"] {
		drop(pubspec(&part.repeat(5000)));
	}
}
