use std::fs::{self, Metadata};
use std::path::Path;
use std::time::SystemTime;

use rust::{MemberDepth, Membership, UnitShelf};
use trace::{Access, Place, Role};

use crate::program::run;
use crate::sandbox::Sandbox;

pub(crate) fn beside_the_shelf<Output>(sandbox: &Sandbox, act: impl FnOnce() -> Output) -> Output {
	let started = now(sandbox);
	with_shelf(sandbox, |shelf| {
		shelf.settle(started, sandbox.force).unwrap();
	});
	let output = act();
	with_shelf(sandbox, |shelf| shelf.record(&[], started).unwrap());
	output
}

fn now(sandbox: &Sandbox) -> SystemTime {
	let mark = sandbox.path("mark");
	fs::write(&mark, "").unwrap();
	fs::metadata(mark).unwrap().modified().unwrap()
}

fn with_shelf(sandbox: &Sandbox, act: impl FnOnce(&UnitShelf<'_>)) {
	let root = sandbox.root();
	let target_dir = sandbox.path(sandbox.target);
	let argument_list: Vec<&str> = MemberDepth::Graph
		.argument_list()
		.into_iter()
		.chain(["--offline"])
		.collect();
	let metadata = run("cargo", &argument_list, &root, &sandbox.env_list());
	let role = |path: &Path, _: Access| {
		if path.starts_with(&target_dir) {
			return Role::Never;
		}
		Role::Tree {
			id: None,
			path: path.strip_prefix(&root).unwrap_or(path).to_path_buf(),
		}
	};
	let content = |path: &Path, _: &Metadata| fs::read_to_string(path);
	act(&UnitShelf {
		membership: &Membership::read(&metadata.stdout).unwrap(),
		place: &Place::new(&root, &role, &content),
		target_dir: &target_dir,
		tree: &sandbox.tree(),
	});
}
