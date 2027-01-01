use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use capture::{Call, Capture as _, System};
use object::{AtomTable, LinkedProgram, linked_program};
use once::Key;
use reach::{FlagMap, Link, ProgramReach, Undecided, program_reach};

use crate::compiled::{Built, Workshop, exists};
use crate::program::program_on_path;

const FIXED_OPTION_LIST: [&str; 4] = [
	"--entry=main",
	"--unresolved-symbols=ignore-all",
	"-o",
	"program",
];

#[derive(Clone, Copy, Debug)]
pub(crate) enum Linker {
	Gnu,
	Lld,
}

#[derive(Clone)]
pub(crate) struct LinkedFile {
	pub content: Vec<u8>,
	pub link: Link,
	pub table_list: Vec<Arc<AtomTable>>,
}

impl LinkedFile {
	pub(crate) fn decided(&self, flag: Option<&FlagMap>) -> Result<ProgramReach, Undecided> {
		program_reach(&self.link, &self.program(), &self.table_list, flag)
	}

	pub(crate) fn known_by(mut self, argument_list: &[&str]) -> Self {
		let known_list: Vec<OsString> = argument_list.iter().map(OsString::from).collect();
		self.link = Link::new(&known_list, &exists);
		self.link.read_content(&|path| fs::read(path));
		self
	}

	pub(crate) fn program(&self) -> LinkedProgram<'_> {
		linked_program(&self.content).unwrap()
	}

	pub(crate) fn reach(&self) -> ProgramReach {
		self.decided(None).unwrap()
	}

	pub(crate) fn root(&self) -> Key {
		self.reach().root
	}
}

impl Linker {
	pub(crate) const ALL: [Self; 2] = [Self::Gnu, Self::Lld];

	fn kind_list(self) -> Vec<String> {
		match self {
			Self::Gnu => Vec::new(),
			Self::Lld => vec!["-flavor".to_owned(), "gnu".to_owned()],
		}
	}

	pub(crate) fn link(self, built_list: &[&Built], option_list: &[&str]) -> LinkedFile {
		let workshop = Workshop::new();
		let mut argument_list = self.kind_list();
		for (at, built) in built_list.iter().enumerate() {
			let file = format!("{at}-{name}", name = built.file);
			fs::write(workshop.path(&file), &built.content).unwrap();
			argument_list.push(file);
		}
		argument_list.extend(
			FIXED_OPTION_LIST
				.iter()
				.chain(option_list)
				.map(|option| (*option).to_owned()),
		);
		let known_list: Vec<&str> = argument_list.iter().map(String::as_str).collect();
		workshop.run_file(&self.program(), &known_list);
		LinkedFile {
			content: fs::read(workshop.path("program")).unwrap(),
			link: Link::default(),
			table_list: built_list
				.iter()
				.map(|built| Arc::clone(&built.table))
				.collect(),
		}
	}

	fn program(self) -> PathBuf {
		match self {
			Self::Gnu => program_on_path("ld"),
			Self::Lld => {
				let call = Call::new(program_on_path("rustc"), env::temp_dir())
					.argument_list(["--print", "target-libdir"]);
				let captured = System.run(&call).unwrap();
				let folder = String::from_utf8(captured.stdout).unwrap();
				PathBuf::from(folder.trim())
					.with_file_name("bin")
					.join("rust-lld")
			}
		}
	}
}
