use std::fs::File;

use object::{LinkedProgram, SlotTarget, linked_program, program_content};

use crate::workshop::Workshop;

const KIND_LIST: [&[&str]; 7] = [
	&["-no-pie"],
	&["-pie"],
	&["-pie", "-rdynamic"],
	&["-pie", "-Wl,-z,pack-relative-relocs"],
	&["-pie", "-Wl,--gc-sections"],
	&["-static"],
	&["-static-pie"],
];
const LINKER_LIST: [&str; 2] = ["bfd", "lld"];
const ONE: &str = "int one(void) { return 1; }";
const PROGRAM: &str = "
#define START(at) __attribute__((constructor(at), used)) static void
extern int one(void), two(void); int seen;
START(300) late(void) { seen = seen * 3 + 1; }
START(200) early(void) { seen = seen * 5 + 2; }
__attribute__((destructor)) static void last(void) { seen = 9; }
#ifdef CALL
void _start(void) { seen += one() + two(); for (;;); }
#else
void _start(void) { for (;;); }
#endif
";
const TWO: &str = "int two(void) { return 2; }";

fn slot_name_list<'program>(
	program: &'program LinkedProgram<'_>,
	section: &str,
) -> Vec<&'program [u8]> {
	program
		.slot_list
		.iter()
		.filter(|slot| slot.section == section.as_bytes())
		.map(|slot| match slot.target {
			SlotTarget::Address(address) => program
				.name_list
				.iter()
				.find(|place| place.address == address)
				.map_or(&b"unnamed"[..], |place| place.name),
			SlotTarget::Import(name) => name,
		})
		.collect()
}

fn linked(workshop: &Workshop, linker: &str, option_list: &[&str]) -> Vec<u8> {
	let choice = format!("-fuse-ld={linker}");
	let folder = workshop.lld_folder();
	let fixed = [
		"-nostdlib",
		"-nostartfiles",
		"-fPIC",
		"-Wl,--build-id=none",
		&folder,
		&choice,
	];
	workshop.output("part.c", PROGRAM, "cc", &[&fixed, option_list].concat())
}

#[test]
fn constructors_are_told_in_order_in_every_kind_of_program() {
	let workshop = Workshop::new();
	for linker in LINKER_LIST {
		for kind in KIND_LIST {
			let content = linked(&workshop, linker, kind);
			let program = linked_program(&content).unwrap();

			assert_eq!(
				slot_name_list(&program, ".init_array"),
				[b"early".as_slice(), b"late"],
				"{linker} {kind:?}"
			);
			assert_eq!(slot_name_list(&program, ".fini_array"), [b"last"]);
			assert_eq!(program.needed_list, [b""; 0], "{linker} {kind:?}");
			assert!(program.has_name_table);
		}
	}
}

#[test]
fn shared_libraries_are_told_in_order_and_only_when_asked_for() {
	let workshop = Workshop::new();
	for (name, source) in [("one", ONE), ("two", TWO)] {
		let file = format!("{name}.c");
		let soname = format!("-Wl,-soname,lib{name}.so.7");
		let option_list = ["-shared", "-fPIC", "-nostdlib", &soname];
		let content = workshop.output(&file, source, "cc", &option_list);
		workshop.write(&format!("lib{name}.so"), &content);
	}
	let common = [
		"-pie",
		"-Wl,--as-needed",
		"-L.",
		"-ltwo",
		"-lone",
		"-Wl,-rpath,/some/folder",
	];
	for linker in LINKER_LIST {
		let quiet = linked(&workshop, linker, &common);
		let calling = linked(&workshop, linker, &[&["-DCALL"], &common[..]].concat());
		let program = linked_program(&calling).unwrap();

		assert_eq!(
			program.needed_list,
			[b"libtwo.so.7", b"libone.so.7"],
			"{linker}"
		);
		assert_eq!(program.folder_list, [b"/some/folder"], "{linker}");
		assert_eq!(linked_program(&quiet).unwrap().needed_list, [b""; 0]);
	}
}

#[test]
fn program_without_names_says_so() {
	let workshop = Workshop::new();
	for linker in LINKER_LIST {
		let content = linked(&workshop, linker, &["-pie", "-s"]);
		let program = linked_program(&content).unwrap();

		assert!(!program.has_name_table, "{linker}");
		assert_eq!(program.slot_list.len(), 3, "{linker}");
	}
}

#[test]
fn part_of_a_program_that_is_read_tells_the_same() {
	let workshop = Workshop::new();
	let content = linked(&workshop, "bfd", &["-pie", "-g"]);
	let partial = program_content(&File::open(workshop.path("output")).unwrap()).unwrap();

	assert_ne!(partial, content);
	assert_eq!(linked_program(&partial), linked_program(&content));
}
