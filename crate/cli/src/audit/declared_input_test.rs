use std::collections::BTreeSet;
use std::path::PathBuf;

use super::declared_input::{AuditResult, DeclaredInput, StepRead};

fn path_set(name_list: &[&str]) -> BTreeSet<PathBuf> {
	name_list.iter().map(PathBuf::from).collect()
}

fn step(named_list: &[&str], read_list: &[&str]) -> StepRead {
	StepRead {
		named_set: path_set(named_list),
		read_set: path_set(read_list),
	}
}

#[test]
fn what_is_read_and_declared_is_not_reported() {
	let declared = DeclaredInput {
		own_set: path_set(&["a.sh", "b.sh"]),
		shared_set: path_set(&[".shellcheckrc"]),
	};
	let step_list = [
		step(&["a.sh"], &["a.sh", ".shellcheckrc"]),
		step(&["b.sh"], &["b.sh"]),
	];
	assert_eq!(declared.compared(&step_list), AuditResult::default());
}

#[test]
fn a_judged_file_read_while_another_is_judged_is_undeclared() {
	let declared = DeclaredInput {
		own_set: path_set(&["a.sh", "b.sh"]),
		shared_set: BTreeSet::new(),
	};
	let step_list = [
		step(&["a.sh"], &["a.sh", "b.sh"]),
		step(&["b.sh"], &["b.sh"]),
	];
	assert_eq!(
		declared.compared(&step_list).undeclared_set,
		path_set(&["b.sh"])
	);
}

#[test]
fn a_declared_file_that_no_step_reads_is_unread() {
	let declared = DeclaredInput {
		own_set: BTreeSet::new(),
		shared_set: path_set(&["data.json", "never.json"]),
	};
	assert_eq!(
		declared.compared(&[step(&[], &["data.json", "other.json"])]),
		AuditResult {
			undeclared_set: path_set(&["other.json"]),
			unread_set: path_set(&["never.json"]),
		}
	);
}
