use crate::gate::FORCE;
use crate::project::Project;

const BYTECODE: &str = "__pycache__/a.cpython-313.pyc";

#[test]
fn bytecode_made_in_the_second_of_an_edit_is_gone_before_the_run() {
	let project = Project::new("[check.a]\ncommand = [\"tool\"]\n");
	project.tool("tool", &format!("[ ! -e {BYTECODE} ]"));
	project.write(".gitignore", "__pycache__\n");
	project.write("a.py", "1\n");
	project.write(BYTECODE, "old");
	assert_eq!(project.code(&FORCE), 0_i32);
}
