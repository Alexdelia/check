use crate::test_support::{Sandbox, command};

#[test]
fn source_searches_the_store_of_the_machine() {
	let mut sandbox = Sandbox::new();
	drop(sandbox.program("nix/store/aaa-tool/bin/tool", "x"));
	sandbox.search_in(&["nix/store/aaa-tool/bin"]);
	sandbox.set("API_TOKEN", "hunter2");
	let store = sandbox.store();
	let source = sandbox.source(&store);
	let environment = source.environment(&command(&["tool"])).unwrap();
	assert_eq!(
		sandbox.part(&command(&["tool"]), "program tool"),
		"aaa-tool"
	);
	assert_ne!(environment.part_map["program tool"], "aaa-tool");
	assert!(!format!("{source:?}").contains("hunter2"));
}
