use trace::Unseen;

use crate::project::Project;

#[test]
fn internet_connection_of_a_real_program_is_named() {
	let Some(project) = Project::with_tracer() else {
		return;
	};
	let trace = project.trace(&["-c", "(: </dev/tcp/127.0.0.1/1) 2>/dev/null; :"]);
	assert_eq!(
		trace.unseen_list,
		[Unseen::Network("127.0.0.1:1".to_owned())]
	);
}

#[test]
fn name_with_odd_bytes_comes_back_from_the_real_tracer() {
	let Some(project) = Project::with_tracer() else {
		return;
	};
	let name = "a <b> \"c\"\n\\1\t\u{e9}7";
	project.write(name, "");
	let trace = project.trace(&["-c", ": <\"$1\"", "shell", name]);
	assert!(trace.access_map.contains_key(&project.path(name)));
}
