use crate::preset::preset_file::parsed;
use crate::test_support::sample_load::load_repository;
use crate::{FILE_NAME, Replacement, preset};

const HOOK_ARGUMENT: &str = include_str!("../test_support/sample/hook_argument.tsv");
const NOTHING: &str = "-";
const START: &str = "[preset]\nkind = \"policy\"\ntext = true\n";

fn refusal(line: &str) -> String {
	parsed("ascii-only", &format!("{START}{line}"))
		.unwrap_err()
		.to_string()
}

#[test]
fn a_preset_names_the_hooks_it_stands_for() {
	assert_eq!(
		preset("line-ending").unwrap().replaces,
		[Replacement {
			id_list: vec!["mixed-line-ending".to_owned()],
			source_list: vec!["pre-commit/pre-commit-hooks".to_owned()],
		}]
	);
	assert_eq!(preset("no-comment").unwrap().replaces, []);
}

#[test]
fn a_hook_needs_its_id_and_its_source() {
	assert!(refusal("replaces = [{ id = [\"a\"] }]").contains("needs 'source'"));
	assert!(refusal("replaces = [{ source = [\"a/b\"] }]").contains("needs 'id'"));
	assert!(refusal("replaces = [{ id = [], source = [\"a/b\"] }]").contains("'id'"));
	assert!(refusal("replaces = [\"a\"]").contains("table"));
}

#[test]
fn an_argument_many_projects_give_a_hook_has_a_place_here() {
	let mut row_count = 0_usize;
	for row in HOOK_ARGUMENT.lines().skip(1) {
		let cell_list: Vec<&str> = row.split('\t').collect();
		let [hook, argument, _, name, setting] = *cell_list.as_slice() else {
			panic!("{row}");
		};
		let text = if name == NOTHING {
			assert_eq!(hook, "no-commit-to-branch", "{argument}");
			if setting == NOTHING {
				continue;
			}
			format!("preset = [\"syntax\"]\n[hook]\n{setting}\n")
		} else {
			let replaces = &preset(name).unwrap().replaces;
			assert!(
				replaces
					.iter()
					.any(|hook_list| hook_list.id_list.iter().any(|id| id == hook)),
				"{hook}"
			);
			if setting == NOTHING {
				format!("preset = [\"{name}\"]\n")
			} else {
				format!("[check.{name}]\n{setting}\n")
			}
		};
		let project = load_repository(&[(FILE_NAME, &text)]).unwrap();
		assert_eq!(project.warning_list, [""; 0], "{row}");
		row_count = row_count.saturating_add(1);
	}
	assert_eq!(row_count, 10);
}
