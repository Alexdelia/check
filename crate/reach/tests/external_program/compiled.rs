use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use capture::{Call, Capture as _, System};
use object::{AtomTable, archive_table, object_table};
use reach::{Link, ProgramReach, program_reach};
use tempfile::TempDir;

use crate::program::program_on_path;

pub(crate) struct Workshop {
	folder: TempDir,
}

impl Workshop {
	pub(crate) fn archive(&self, name: &str, member_list: &[(&str, &str)]) -> Arc<AtomTable> {
		let file = format!("lib{name}.a");
		let mut argument_list = vec!["rcs".to_owned(), file.clone()];
		for (member, source) in member_list {
			drop(self.compiled_c(member, source));
			argument_list.push(format!("{member}.o"));
		}
		let known_list: Vec<&str> = argument_list.iter().map(String::as_str).collect();
		self.run("ar", &known_list);
		Arc::new(archive_table(&fs::read(self.path(&file)).unwrap()).unwrap())
	}

	pub(crate) fn assembled(&self, name: &str, source: &str) -> Arc<AtomTable> {
		self.write(&format!("{name}.s"), source);
		self.run("as", &[&format!("{name}.s"), "-o", &format!("{name}.o")]);
		self.object(&format!("{name}.o"))
	}

	pub(crate) fn compiled_c(&self, name: &str, source: &str) -> Arc<AtomTable> {
		self.write(&format!("{name}.c"), source);
		let output = format!("{name}.o");
		self.run("cc", &["-c", "-O1", &format!("{name}.c"), "-o", &output]);
		self.object(&output)
	}

	pub(crate) fn library(&self, name: &str, source: &str, option_list: &[&str]) -> Arc<AtomTable> {
		self.write(&format!("{name}.rs"), source);
		let file = format!("{name}.rs");
		let fixed = ["--crate-type=rlib", "--edition=2024", &file];
		self.run("rustc", &[&fixed, option_list].concat());
		Arc::new(archive_table(&fs::read(self.path(&format!("lib{name}.rlib"))).unwrap()).unwrap())
	}

	pub(crate) fn new() -> Self {
		Self {
			folder: TempDir::new().unwrap(),
		}
	}

	pub(crate) fn object(&self, name: &str) -> Arc<AtomTable> {
		Arc::new(object_table(&fs::read(self.path(name)).unwrap()).unwrap())
	}

	pub(crate) fn path(&self, name: &str) -> PathBuf {
		self.folder.path().join(name)
	}

	pub(crate) fn run(&self, program: &str, argument_list: &[&str]) {
		let call = Call::new(program_on_path(program), self.folder.path())
			.env_clear()
			.env("HOME", self.folder.path())
			.env("PATH", env::var_os("PATH").unwrap())
			.env("RUSTC_BOOTSTRAP", "1")
			.env("TMPDIR", self.folder.path())
			.argument_list(argument_list);
		let captured = System.run(&call).unwrap();
		assert!(captured.passed(), "{program} failed: {captured:?}");
	}

	pub(crate) fn tests(&self, source: &str, option_list: &[&str]) -> Arc<AtomTable> {
		self.write("case.rs", source);
		let fixed = [
			"--test",
			"--edition=2024",
			"--emit=obj",
			"case.rs",
			"-ocase.o",
		];
		self.run("rustc", &[&fixed, option_list].concat());
		self.object("case.o")
	}

	pub(crate) fn write(&self, name: &str, content: &str) {
		fs::write(self.path(name), content).unwrap();
	}
}

pub(crate) fn changed(before: &ProgramReach, after: &ProgramReach) -> BTreeSet<String> {
	assert!(
		before.test_map.keys().eq(after.test_map.keys()),
		"the tests differ"
	);
	before
		.test_map
		.iter()
		.filter(|(name, test)| after.test_map[*name].reach != test.reach)
		.map(|(name, _)| name.clone())
		.collect()
}

pub(crate) fn reach(table_list: &[&Arc<AtomTable>]) -> ProgramReach {
	let owned_list: Vec<_> = table_list.iter().copied().cloned().collect();
	program_reach(&Link::default(), &owned_list, None).unwrap()
}

pub(crate) fn set(name_list: &[&str]) -> BTreeSet<String> {
	name_list.iter().map(|name| (*name).to_owned()).collect()
}

pub(crate) fn exists(path: &Path) -> bool {
	path.is_file()
}
