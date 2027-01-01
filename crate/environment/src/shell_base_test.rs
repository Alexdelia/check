use std::path::Path;
use std::sync::Arc;

use shell::ShellEnv;

use crate::shell_base::ShellBase;
use crate::variable_part::value_text;

const PART: &str = "environment DX_DIR";

fn shell(value: &str) -> ShellEnv {
	ShellEnv {
		path_list: Vec::new(),
		variable_map: [("DX_DIR".into(), value.into())].into(),
		..ShellEnv::default()
	}
}

#[test]
fn same_shell_and_root_are_worked_out_once() {
	let root = Path::new("/absent/one");
	let one = ShellBase::shared(&shell("a"), root);
	assert!(Arc::ptr_eq(&one, &ShellBase::shared(&shell("a"), root)));
}

#[test]
fn another_value_or_root_never_gets_the_known_answer() {
	let (one, other) = (Path::new("/absent/one"), Path::new("/absent/other"));
	let inside = shell("/absent/one/lib");
	assert_eq!(
		ShellBase::shared(&inside, one).part_map[PART],
		value_text("{root}/lib".as_ref())
	);
	assert_eq!(
		ShellBase::shared(&inside, other).part_map[PART],
		value_text("/absent/one/lib".as_ref())
	);
	assert_eq!(
		ShellBase::shared(&shell("b"), other).part_map[PART],
		value_text("b".as_ref())
	);
}
