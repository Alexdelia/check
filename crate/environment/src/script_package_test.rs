use std::fs;

use jiff::SignedDuration;

use crate::test_support::{Sandbox, preset_command};

fn part(sandbox: &Sandbox) -> String {
	sandbox.part(&preset_command(&["tool"]), "program tool")
}

#[test]
fn upgraded_python_package_changes_the_script_that_loads_it() {
	let mut sandbox = Sandbox::new();
	let package = "venv/lib/python3.13/site-packages/tool-1.0.dist-info";
	let script = sandbox.program(
		"venv/bin/tool",
		"#!/venv/bin/python\nfrom tool import main\nmain()\n",
	);
	drop(sandbox.write(&format!("{package}/METADATA"), ""));
	drop(sandbox.link("bin/tool", script));
	let one = part(&sandbox);
	assert_eq!(part(&sandbox), one);
	fs::rename(
		sandbox.path(package),
		sandbox.path("venv/lib/python3.13/site-packages/tool-1.1.dist-info"),
	)
	.unwrap();
	sandbox.now += SignedDuration::from_secs(1);
	assert_ne!(part(&sandbox), one);
}

#[test]
fn upgraded_node_package_changes_the_script_that_loads_it() {
	let sandbox = Sandbox::new();
	let script = sandbox.program(
		"lib/node_modules/tool/bin/tool.js",
		"#!/usr/bin/env node\nrequire('../dist')\n",
	);
	drop(sandbox.link("bin/tool", script));
	let manifest = "lib/node_modules/tool/package.json";
	drop(sandbox.write(manifest, "{ \"version\": \"1\" }"));
	let one = part(&sandbox);
	assert_eq!(part(&sandbox), one);
	drop(sandbox.write(manifest, "{ \"version\": \"2\" }"));
	assert_ne!(part(&sandbox), one);
}
