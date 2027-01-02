use reach::Undecided;

use crate::compiled::{Built, Workshop};
use crate::linked_file::Linker;

const LIST: &str = "extern char __start_items[], __stop_items[];
	int main(void) { return __stop_items - __start_items; }";

fn nameless(workshop: &Workshop, content: &str) -> Built {
	let source = format!(".section items,\"aw\",@progbits\n{content}\n");
	workshop.assembled("nameless", &source)
}

fn wide(workshop: &Workshop, name: &str) -> Built {
	let source = format!(
		".section items,\"aw\",@progbits\n.balign 32\n.globl {name}\n{name}: .quad 1, 2, 3\n"
	);
	workshop.assembled(name, &source)
}

#[test]
fn element_without_a_name_is_seen_where_the_linker_could_have_filled() {
	let workshop = Workshop::new();
	let main = workshop.compiled_c_with("main", LIST, &["-fPIE"]);
	let first = wide(&workshop, "first");
	let second = wide(&workshop, "second");
	let plain = nameless(&workshop, ".long 5");
	let pointer = nameless(&workshop, ".quad main");
	let undecided = Err(Undecided::Ambiguous("items".to_owned()));

	for linker in Linker::ALL {
		for kind in ["-no-pie", "-pie"] {
			let told = |list: &[&Built]| linker.link(list, &[kind]).decided(None).map(drop);

			assert_eq!(told(&[&main, &first, &second]), Ok(()), "{linker:?} {kind}");
			for hidden in [&plain, &pointer] {
				for list in [
					[&main, &first, hidden, &second],
					[&main, &first, &second, hidden],
				] {
					assert_eq!(told(&list), undecided, "{linker:?} {kind}");
				}
			}
		}
	}
}

#[test]
fn size_that_an_element_of_zeros_adds_counts() {
	let workshop = Workshop::new();
	let main = workshop.compiled_c_with("main", LIST, &["-fPIE"]);
	let first = wide(&workshop, "first");
	let zero = nameless(&workshop, ".long 0");

	for linker in Linker::ALL {
		let root = |list: &[&Built]| linker.link(list, &[]).root();

		assert_ne!(
			root(&[&main, &first]),
			root(&[&main, &first, &zero]),
			"{linker:?}"
		);
	}
}
