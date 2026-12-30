use std::fs;

use workspace::Target;

use crate::absent_setting::with_first_commit;
use crate::sandbox::{PLAIN, Sandbox, hooked, name_list};

const OTHER: &str = "[check.other]\ncommand = [\"true\"]\n";

fn message_list(sandbox: &Sandbox) -> Vec<String> {
	let message = sandbox.root.join(".git/COMMIT_EDITMSG");
	let workspace = sandbox.ready(&hooked(None, Target::Message(message)));
	name_list(&workspace)
		.into_iter()
		.map(str::to_owned)
		.collect()
}

#[test]
fn message_is_judged_with_the_setting_of_the_index() {
	let mut sandbox = with_first_commit(&[("check.toml", PLAIN)]);

	fs::remove_file(sandbox.root.join("check.toml")).unwrap();
	assert_eq!(message_list(&sandbox), ["a"]);
	sandbox.write("check.toml", "broken");
	assert_eq!(message_list(&sandbox), ["a"]);

	let partial = sandbox.root.join(".git/next-index-1");
	let _: u64 = fs::copy(sandbox.root.join(".git/index"), &partial).unwrap();
	sandbox.write("check.toml", OTHER);
	sandbox.run(&["add", "check.toml"]);
	assert_eq!(message_list(&sandbox), ["other"]);
	sandbox.set("GIT_INDEX_FILE", ".git/next-index-1");
	assert_eq!(message_list(&sandbox), ["a"]);
}

#[test]
fn message_is_judged_with_a_setting_only_the_disk_holds() {
	let sandbox = with_first_commit(&[(".gitignore", "check.toml\n")]);
	sandbox.write("check.toml", OTHER);

	assert_eq!(message_list(&sandbox), ["other"]);
}
