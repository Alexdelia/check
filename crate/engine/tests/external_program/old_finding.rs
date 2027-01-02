use crate::project::Project;

const LINT: &str = "pub fn same(list: &[u8]) -> bool {\n\tlist.len() == 0\n}\n";
const LOCK: &str = "version = 4\n\n[[package]]\nname = \"apart\"\nversion = \"0.1.0\"\n\n[[package]]\nname = \"lower\"\nversion = \"0.1.0\"\n\n[[package]]\nname = \"upper\"\nversion = \"0.1.0\"\ndependencies = [\n \"lower\",\n]\n";
const ROOT: &str = "[workspace]\nmembers = [\"apart\", \"lower\", \"upper\"]\nresolver = \"3\"\n";
const RUN: [&str; 1] = ["run"];

fn project() -> Project {
	let project = Project::new("preset = [\"clippy\"]\n");
	project.write("Cargo.toml", ROOT);
	project.write("Cargo.lock", LOCK);
	project.write(".gitignore", "target\n");
	for (name, dependency) in [
		("apart", ""),
		("lower", ""),
		("upper", "lower = { path = \"../lower\" }\n"),
	] {
		project.write(
			&format!("{name}/Cargo.toml"),
			&format!(
				"[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[dependencies]\n{dependency}"
			),
		);
		project.write(&format!("{name}/src/lib.rs"), LINT);
	}
	project.commit("base");
	project.git(&["update-ref", "refs/heads/main", "HEAD"]);
	project
}

fn text(project: &Project, code: i32) -> String {
	let captured = project.check(&RUN);
	let text = project.masked(&captured);
	assert_eq!(captured.code, Some(code), "{text}");
	text
}

#[test]
fn lint_of_a_package_no_edit_reaches_is_a_number() {
	let project = project();
	project.write("apart/src/lib.rs", "pub fn nothing() {}\n");
	assert!(text(&project, 0_i32).contains("OLD 2"));
	assert!(text(&project, 0_i32).contains("OLD 2"));
	assert_eq!(project.code(&["run", "full"]), 1_i32);

	project.write("apart/src/lib.rs", &format!("{LINT}\n"));
	let touched = text(&project, 1_i32);
	assert!(touched.contains("apart/src/lib.rs"), "{touched}");
	assert!(!touched.contains("upper/src/lib.rs"), "{touched}");
	assert!(touched.contains("OLD 2"), "{touched}");
}

#[test]
fn lint_above_an_edit_counts_until_the_base_was_judged() {
	let project = project();
	let edit = "pub fn nothing() {}\n";
	project.write("lower/src/lib.rs", edit);
	let unknown = text(&project, 1_i32);
	assert!(unknown.contains("upper/src/lib.rs"), "{unknown}");
	assert!(unknown.contains("OLD 1"), "{unknown}");

	project.write("lower/src/lib.rs", LINT);
	assert_eq!(project.code(&["run", "full"]), 1_i32);
	project.write("lower/src/lib.rs", edit);
	assert!(text(&project, 0_i32).contains("OLD 2"));
}

#[test]
fn error_in_an_untouched_file_always_counts() {
	let project = project();
	project.write(
		"upper/src/lib.rs",
		"pub fn broken() -> u8 {\n\tlower::lost()\n}\n",
	);
	project.commit("broken");
	project.git(&["update-ref", "refs/heads/main", "HEAD"]);
	assert_eq!(project.code(&["run", "full"]), 1_i32);
	project.write("apart/src/lib.rs", "pub fn nothing() {}\n");
	let broken = text(&project, 1_i32);
	assert!(broken.contains("upper/src/lib.rs"), "{broken}");
}
