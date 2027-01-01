use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use capture::{Call, Capture as _, System};
use object::{AtomTable, archive_table, object_table};
use reach::ProgramReach;
use tempfile::TempDir;

use crate::linked_file::Linker;
use crate::program::program_on_path;

#[derive(Clone)]
pub(crate) struct Built {
	pub content: Vec<u8>,
	pub file: String,
	pub table: Arc<AtomTable>,
}

pub(crate) struct Workshop {
	folder: TempDir,
}

impl Workshop {
	pub(crate) fn archive(&self, name: &str, member_list: &[(&str, &str)]) -> Built {
		let built_list: Vec<Built> = member_list
			.iter()
			.map(|(member, source)| self.compiled_c(member, source))
			.collect();
		self.archive_of(name, &built_list.iter().collect::<Vec<_>>())
	}

	pub(crate) fn archive_of(&self, name: &str, built_list: &[&Built]) -> Built {
		let file = format!("lib{name}.a");
		if self.path(&file).exists() {
			fs::remove_file(self.path(&file)).unwrap();
		}
		let member_list = built_list.iter().map(|built| built.file.as_str());
		let argument_list: Vec<&str> = ["rcs", &file].into_iter().chain(member_list).collect();
		self.run("ar", &argument_list);
		self.built(&file)
	}

	pub(crate) fn assembled(&self, name: &str, source: &str) -> Built {
		self.write(&format!("{name}.s"), source);
		self.run("as", &[&format!("{name}.s"), "-o", &format!("{name}.o")]);
		self.built(&format!("{name}.o"))
	}

	pub(crate) fn built(&self, file: &str) -> Built {
		let content = fs::read(self.path(file)).unwrap();
		let is_object = Path::new(file)
			.extension()
			.is_some_and(|extension| extension == "o");
		let table = if is_object {
			object_table(&content)
		} else {
			archive_table(&content)
		};
		Built {
			content,
			file: file.to_owned(),
			table: Arc::new(table.unwrap()),
		}
	}

	pub(crate) fn compiled_c(&self, name: &str, source: &str) -> Built {
		self.compiled_c_with(name, source, &["-fno-pic"])
	}

	pub(crate) fn compiled_c_with(&self, name: &str, source: &str, option_list: &[&str]) -> Built {
		self.write(&format!("{name}.c"), source);
		let output = format!("{name}.o");
		let file = format!("{name}.c");
		let fixed = ["-c", "-O1", "-ffunction-sections", &file, "-o", &output];
		self.run("cc", &[&fixed, option_list].concat());
		self.built(&output)
	}

	pub(crate) fn library(&self, name: &str, source: &str, option_list: &[&str]) -> Built {
		self.write(&format!("{name}.rs"), source);
		let file = format!("{name}.rs");
		let fixed = ["--crate-type=rlib", "--edition=2024", &file];
		self.run("rustc", &[&fixed, option_list].concat());
		self.built(&format!("lib{name}.rlib"))
	}

	pub(crate) fn new() -> Self {
		Self {
			folder: TempDir::new().unwrap(),
		}
	}

	pub(crate) fn path(&self, name: &str) -> PathBuf {
		self.folder.path().join(name)
	}

	pub(crate) fn run(&self, program: &str, argument_list: &[&str]) {
		self.run_file(&program_on_path(program), argument_list);
	}

	pub(crate) fn run_file(&self, program: &Path, argument_list: &[&str]) {
		let call = Call::new(program, self.folder.path())
			.env_clear()
			.env("HOME", self.folder.path())
			.env("PATH", env::var_os("PATH").unwrap())
			.env("RUSTC_BOOTSTRAP", "1")
			.env("TMPDIR", self.folder.path())
			.argument_list(argument_list);
		let captured = System.run(&call).unwrap();
		assert!(
			captured.passed(),
			"{program} failed: {text}",
			program = program.display(),
			text = captured.error_text()
		);
	}

	pub(crate) fn shared_library(&self, name: &str, source: &str, option_list: &[&str]) -> String {
		let (file, output) = (format!("{name}.c"), format!("lib{name}.so"));
		self.write(&file, source);
		let fixed = ["-shared", "-fPIC", "-nostdlib", &file, "-o", &output];
		self.run("cc", &[&fixed, option_list].concat());
		self.path(&output).to_str().unwrap().to_owned()
	}

	pub(crate) fn tests(&self, source: &str, option_list: &[&str]) -> Built {
		self.write("case.rs", source);
		let fixed = [
			"--test",
			"--edition=2024",
			"--emit=obj",
			"case.rs",
			"-ocase.o",
		];
		self.run("rustc", &[&fixed, option_list].concat());
		self.built("case.o")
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

pub(crate) fn reach(built_list: &[&Built]) -> ProgramReach {
	Linker::Gnu.link(built_list, &[]).reach()
}

pub(crate) fn set(name_list: &[&str]) -> BTreeSet<String> {
	name_list.iter().map(|name| (*name).to_owned()).collect()
}

pub(crate) fn exists(path: &Path) -> bool {
	path.is_file()
}
