use source::Code;

use crate::foreign_variable::ForeignVariable;
use crate::test_support::Project;

fn is_read(project: &Project, text: &str) -> bool {
	project.with_request(|request| {
		ForeignVariable::of(request, &[request.root]).is_read(&Code::of(text).variable_read())
	})
}

#[test]
fn variable_of_a_cargo_config_is_foreign() {
	let project = Project::new();
	let text_list = ["env!(\"DOC\")", "env::var(\"DOC\")", "env::var(name)"];
	for text in text_list {
		assert!(!is_read(&project, text), "{text}");
	}
	project.write(".cargo/config.toml", "[env]\nDOC = \"../doc\"\n");
	for text in text_list {
		assert!(is_read(&project, text), "{text}");
	}
	assert!(!is_read(&project, "env!(\"CARGO_PKG_NAME\")"));
}

#[test]
fn variable_that_holds_the_project_is_foreign() {
	let mut project = Project::new();
	let inside = project.path("doc").into();
	project.env_list.push(("DOC".into(), inside));
	for text in ["env::var(\"DOC\")", "env::vars()", "env::var(\"PWD\")"] {
		assert!(is_read(&project, text), "{text}");
	}
	assert!(!is_read(&project, "env::var(\"HOME\")"));
	assert!(!is_read(&project, "env::var(\"PATH\")"));
}
