use std::path::Path;

use crate::lenient_shell::lenient_shell;

fn shell_of(text: Option<&str>) -> (Option<String>, Vec<String>, bool) {
	let shell = lenient_shell(Path::new("check.toml"), &|_| Ok(text.map(str::to_owned)));
	(shell.attribute, shell.input_list, shell.nix)
}

#[test]
fn shell_is_read_beside_a_table_the_loader_refuses() {
	let text = "[shell]\nnix = true\nattribute = \"ci\"\ninput = [\"nix/shell.nix\"]\n\n[check.x]\nunknown = 1\n";

	assert_eq!(
		shell_of(Some(text)),
		(
			Some("ci".to_owned()),
			vec!["nix/shell.nix".to_owned()],
			true
		)
	);
}

#[test]
fn no_file_and_no_toml_give_no_shell() {
	assert_eq!(shell_of(None), (None, Vec::new(), false));
	assert_eq!(shell_of(Some("[shell")), (None, Vec::new(), false));
}
