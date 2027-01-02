use std::fs;
use std::sync::Arc;

use reach::Undecided;

use crate::compiled::{Built, Workshop};
use crate::linked_file::{LinkedFile, Linker};

const DROP_UNUSED: &str = "--gc-sections";
const TOOLCHAIN_FOLDER: &str = "lib/rustlib/x/lib";

struct Case {
	shared: String,
	workshop: Workshop,
}

impl Case {
	fn library(&self, name: &str, source: &str) -> String {
		let hidden = self.workshop.compiled_c(name, source);
		let archive = self.workshop.archive_of(name, &[&hidden]);
		let path = self.workshop.path(&archive.file);
		path.to_str().unwrap().to_owned()
	}

	fn link(&self, linker: Linker, built_list: &[&Built], option_list: &[&str]) -> LinkedFile {
		linker.link(built_list, &[option_list, &[&self.shared]].concat())
	}

	fn main(&self, call: &str) -> Built {
		let source = format!(
			"extern int level; int shown(void); int value(void); int other(void);
			int main(void) {{ return level + shown() + {call}; }}"
		);
		self.workshop.compiled_c("main", &source)
	}

	fn new() -> Self {
		let workshop = Workshop::new();
		let source = "int level = 1; int shown(void) { return 0; }";
		let shared = workshop.shared_library("c", source, &["-Wl,-soname,libc.so.6"]);
		Self { shared, workshop }
	}
}

fn told(linked: LinkedFile, library_list: &[&str]) -> Result<(), Undecided> {
	linked.known_by(library_list).decided(None).map(drop)
}

fn unknown(name: &str) -> Result<(), Undecided> {
	Err(Undecided::UnknownFunction(name.to_owned()))
}

fn unread() -> Result<(), Undecided> {
	Err(Undecided::UnknownFile("-lv".to_owned()))
}

#[test]
fn function_of_ours_that_the_program_took_from_elsewhere_is_undecided() {
	let case = Case::new();
	let theirs = case.library("v", "int value(void) { return 1; }");
	let ours = case.workshop.compiled_c(
		"ours",
		"__attribute__((weak)) int value(void) { return 8; }",
	);
	let main = case.main("value()");

	for linker in Linker::ALL {
		let foreign = case.link(linker, &[&main, &ours], &["--whole-archive", &theirs]);
		let own = case.link(linker, &[&main, &ours], &[]);

		assert_eq!(told(foreign.clone(), &["-lv", "-lc"]), unread());
		assert_eq!(told(foreign, &["-lunwind", "-lc"]), unknown("value"));
		assert_eq!(told(own.clone(), &["-lv", "-lc"]), Ok(()), "{linker:?}");
		assert_eq!(told(own, &["-lc"]), Ok(()), "{linker:?}");
	}
}

#[test]
fn library_that_gave_only_a_constructor_is_undecided() {
	let case = Case::new();
	let source = |name: &str| {
		format!(
			"int seen; int value(void) {{ return 1; }}
			__attribute__((constructor, visibility(\"hidden\"))) void {name}(void) {{ seen = 2; }}"
		)
	};
	let named = case.library(
		"named",
		&source("set").replace("visibility(\"hidden\")", "used"),
	);
	let helper = case.library("helper", &source("__cpu_indicator_init"));
	let unused = case.workshop.compiled_c(
		"unused",
		"int value(void); int unused(void) { return value(); }",
	);
	let main = case.main("2");

	for linker in Linker::ALL {
		let link = |library: &str| case.link(linker, &[&main, &unused], &[DROP_UNUSED, library]);

		assert_eq!(told(link(&named), &["-lv", "-lc"]), unread(), "{linker:?}");
		assert_eq!(told(link(&named), &["-lc"]), unknown("set"), "{linker:?}");
		assert_eq!(told(link(&helper), &["-lv", "-lc"]), unread(), "{linker:?}");
		assert_eq!(told(link(&helper), &["-lc"]), Ok(()), "{linker:?}");
	}
}

#[test]
fn constructor_without_a_name_is_undecided() {
	let case = Case::new();
	let source = ".text\n.Lhidden: ret\n.section .init_array,\"aw\",@init_array\n.quad .Lhidden\n";
	let mut nameless = case.workshop.assembled("nameless", source);
	nameless.table = Arc::default();
	let main = case.main("2");

	for linker in Linker::ALL {
		let linked = case.link(linker, &[&main, &nameless], &[]);

		assert_eq!(
			told(linked, &["-lc"]),
			Err(Undecided::Ambiguous(".init_array".to_owned())),
			"{linker:?}"
		);
	}
}

#[test]
fn helper_of_the_toolchain_is_told_from_one_of_a_library_by_its_content() {
	let case = Case::new();
	let helper = |value: u32| {
		format!("__attribute__((visibility(\"hidden\"))) int fmaxf(void) {{ return {value}; }}")
	};
	let theirs = case.library("v", &helper(1));
	let toolchain = case.library("toolchain", &helper(2));
	let folder = case.workshop.path(TOOLCHAIN_FOLDER);
	fs::create_dir_all(&folder).unwrap();
	let file = folder.join("libtoolchain.rlib");
	fs::write(&file, fs::read(&toolchain).unwrap()).unwrap();
	let option_list = ["-lv", "-lc", file.to_str().unwrap()];
	let main = case.workshop.compiled_c_with(
		"main",
		"extern int level; int shown(void); int fmaxf(void);
		int main(void) { return level + shown() + fmaxf(); }",
		&["-fno-builtin", "-w"],
	);

	for linker in Linker::ALL {
		let link = |library: &str| case.link(linker, &[&main], &[library]);

		assert_eq!(told(link(&theirs), &option_list), unread(), "{linker:?}");
		assert_eq!(told(link(&toolchain), &option_list), Ok(()), "{linker:?}");
		assert_eq!(told(link(&toolchain), &["-lv", "-lc"]), unread());
		assert_eq!(told(link(&theirs), &["-lc"]), Ok(()), "{linker:?}");
	}
}

#[test]
fn end_of_the_program_is_told_from_a_function_of_this_name() {
	let case = Case::new();
	let library = case.library("v", "int end(void) { return 1; }");
	let main = case.workshop.compiled_c_with(
		"main",
		"extern int level; int shown(void); extern char end[], etext[];
		int main(void) { return level + shown() + (end - etext); }",
		&["-fno-builtin"],
	);

	for linker in Linker::ALL {
		for library_list in [&["-lc"][..], &["-lv", "-lc"]] {
			let own = case.link(linker, &[&main], &[]);
			assert_eq!(told(own, library_list), Ok(()), "{linker:?}");
		}
		let foreign = case.link(linker, &[&main], &[&library]);
		assert_eq!(told(foreign, &["-lc"]), unknown("end"), "{linker:?}");
	}
}

#[test]
fn archive_behind_a_shared_name_counts_with_its_content() {
	let case = Case::new();
	let main = case.main("value()");
	case.workshop.write("libv.so", "INPUT(libreal.a)");
	let script = case.workshop.path("libv.so");

	for linker in Linker::ALL {
		let root = |value: u32| {
			let source = format!(
				"int seen; int value(void) {{ return {value}; }}
				__attribute__((constructor)) static void set(void) {{ seen = {value}; }}"
			);
			let library = case.library("real", &source);
			case.link(linker, &[&main], &[&library])
				.known_by(&[script.to_str().unwrap(), "-lc"])
				.decided(None)
				.map(|found| found.root)
				.unwrap()
		};

		assert_ne!(root(1), root(2), "{linker:?}");
	}
}
