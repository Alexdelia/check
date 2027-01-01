use reach::Undecided;

use crate::compiled::{Built, Workshop};
use crate::linked_file::Linker;

const MAIN: &str = "int value(void); int other(void) { return 2; }
	int main(void) { return value(); }";

struct CProgram {
	calling: Built,
	library: String,
	other: Built,
	shared: String,
}

impl CProgram {
	fn new(workshop: &Workshop) -> Self {
		let shared = workshop.shared_library(
			"c",
			"int level = 1; int shown(void) { return 0; }",
			&["-Wl,-soname,libc.so.6"],
		);
		drop(workshop.archive("unwind", &[("v", "int value(void) { return 1; }")]));
		let main = |call: &str| {
			let source = format!(
				"extern int level; int shown(void); int value(void);
				int main(void) {{ return level + shown() + {call}; }}"
			);
			workshop.compiled_c("main", &source)
		};
		Self {
			calling: main("value()"),
			library: workshop.path("libunwind.a").to_str().unwrap().to_owned(),
			other: main("2"),
			shared,
		}
	}

	fn told(
		&self,
		linker: Linker,
		main: &Built,
		pulling: &[&str],
		library_list: &[&str],
	) -> Result<(), Undecided> {
		let option_list = [pulling, &[&self.library, &self.shared]].concat();
		decided(linker, &[main], &option_list, library_list)
	}
}

fn decided(
	linker: Linker,
	built_list: &[&Built],
	option_list: &[&str],
	library_list: &[&str],
) -> Result<(), Undecided> {
	linker
		.link(built_list, option_list)
		.known_by(library_list)
		.decided(None)
		.map(drop)
}

fn unread(name: &str) -> Result<(), Undecided> {
	Err(Undecided::UnknownFile(name.to_owned()))
}

#[test]
fn shared_library_the_program_needs_is_undecided_until_it_was_read() {
	let workshop = Workshop::new();
	let source = "int value(void) { return 1; }";
	let plain = workshop.shared_library("v", source, &[]);
	let named = workshop.shared_library("w", source, &["-Wl,-soname,libother.so.1"]);
	let main = workshop.compiled_c("main", MAIN);
	let folder = format!("-L{path}", path = workshop.path("").display());

	for linker in Linker::ALL {
		for (library, option, needed) in [
			(&plain, "-lv", plain.as_str()),
			(&named, "-lw", "libother.so.1"),
		] {
			let file = linker.link(&[&main], &["-pie", library]);
			let told =
				|library_list: &[&str]| file.clone().known_by(library_list).decided(None).map(drop);

			assert_eq!(told(&["-lc", option]), unread(needed), "{linker:?}");
			assert_eq!(told(&["-lc"]), unread(needed), "{linker:?}");
			assert_eq!(told(&["-lc", option, &folder]), Ok(()), "{linker:?}");
			assert_eq!(told(&["-lc", library]), Ok(()), "{linker:?}");
		}
	}
}

#[test]
fn static_library_with_a_name_of_the_c_library_is_known_by_what_it_gave() {
	let workshop = Workshop::new();
	let program = CProgram::new(&workshop);
	let library_list = ["-lunwind", "-lc"];

	for linker in Linker::ALL {
		assert_eq!(
			program.told(linker, &program.calling, &[], &library_list),
			Err(Undecided::UnknownFunction("value".to_owned())),
			"{linker:?}"
		);
		assert_eq!(
			program.told(linker, &program.other, &[], &library_list),
			Ok(()),
			"{linker:?}"
		);
	}
}

#[test]
fn static_library_with_a_name_of_the_c_library_that_an_option_pulls_is_undecided() {
	let workshop = Workshop::new();
	let program = CProgram::new(&workshop);

	for linker in Linker::ALL {
		assert_eq!(
			program.told(
				linker,
				&program.other,
				&["--undefined=value"],
				&["-Wl,--undefined=value", "-lunwind", "-lc"],
			),
			Err(Undecided::UnknownFunction("value".to_owned())),
			"{linker:?}"
		);
		assert_eq!(
			program.told(
				linker,
				&program.other,
				&["--whole-archive"],
				&[
					"-Wl,--whole-archive",
					"-lunwind",
					"-Wl,--no-whole-archive",
					"-lc"
				],
			),
			unread("-lunwind"),
			"{linker:?}"
		);
	}
}

#[test]
fn static_library_without_a_known_file_is_undecided_when_the_program_holds_it() {
	let workshop = Workshop::new();
	drop(workshop.archive("v", &[("v", "int value(void) { return 1; }")]));
	let library = workshop.path("libv.a");
	let option_list = [library.to_str().unwrap()];
	let calling = workshop.compiled_c("main", MAIN);
	let other = workshop.compiled_c("main", &MAIN.replace("return value()", "return other()"));

	for linker in Linker::ALL {
		let told = |main: &Built, library_list: &[&str]| {
			decided(linker, &[main], &option_list, library_list)
		};

		assert_eq!(
			told(&calling, &["-lc", "-lv"]),
			Err(Undecided::UnknownFile("-lv".to_owned())),
			"{linker:?}"
		);
		assert_eq!(told(&other, &["-lc", "-lv"]), Ok(()), "{linker:?}");
		assert_eq!(told(&other, &["-Wl,--whole-archive", "-lc"]), Ok(()));
		for (pulling, pulling_list) in [
			("-Wl,--whole-archive", &["--whole-archive"][..]),
			("-Wl,-u,value", &["-u", "value"]),
			("-Wl,-uvalue", &["-uvalue"]),
			("-Wl,--undefined=value", &["--undefined=value"]),
		] {
			let pulled_list = [pulling_list, &option_list].concat();
			assert_eq!(
				decided(linker, &[&other], &pulled_list, &[pulling, "-lv"]),
				unread("-lv"),
				"{linker:?} {pulling}"
			);
		}
	}
}

#[test]
fn name_a_shared_library_takes_from_an_unknown_file_is_undecided() {
	let workshop = Workshop::new();
	let source = "int who(void); int ask(void) { return who(); }";
	let shared = workshop.shared_library("q", source, &[]);
	drop(workshop.archive("e", &[("e", "int who(void) { return 2; }")]));
	let hidden = workshop.path("libe.a");
	let main = workshop.compiled_c("main", "int ask(void); int main(void) { return ask(); }");

	for linker in Linker::ALL {
		let told = |option_list: &[&str]| {
			let library_list = [shared.as_str(), "-le"];
			decided(linker, &[&main], option_list, &library_list)
		};

		assert_eq!(told(&["-pie", &shared]), Ok(()), "{linker:?}");
		assert_eq!(
			told(&["-pie", &shared, "--whole-archive", hidden.to_str().unwrap()]),
			unread("-le"),
			"{linker:?}"
		);
	}
}
