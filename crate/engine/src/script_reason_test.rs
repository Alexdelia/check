use std::path::Path;

use finding::Finding;
use setting::load;

use crate::script_reason::reason_of;

fn told(unit_list: &[&str], path_list: &[&str]) -> Option<String> {
	let project = load(Path::new("check.toml"), &|path| {
		Ok((path == Path::new("check.toml")).then(|| "[check.shellcheck]\n".to_owned()))
	})
	.unwrap();
	let finding_list: Vec<Finding> = path_list
		.iter()
		.map(|path| Finding::error("odd").at(path))
		.collect();
	reason_of(
		&project.check_list[0].file,
		&unit_list.iter().map(Path::new).collect(),
		&finding_list,
	)
}

#[test]
fn only_a_unit_its_name_does_not_show_is_explained() {
	assert_eq!(told(&["a.sh"], &["a.sh"]), None);
	assert_eq!(told(&["bin/b"], &[]), None);
	assert_eq!(
		told(&["a.sh", "bin/b"], &["a.sh", "bin/b", "bin/b"]).as_deref(),
		Some("bin/b is judged for its first lines, 'exclude' can leave it out")
	);
	assert_eq!(
		told(&["bin/b", "c", "d"], &["c", "bin/b", "d"]).as_deref(),
		Some("bin/b, c, d are judged for their first lines, 'exclude' can leave them out")
	);
}

#[test]
fn sourced_file_that_is_no_unit_is_not_explained() {
	assert_eq!(told(&["a.sh"], &["lib.inc", "lib/common"]), None);
}
