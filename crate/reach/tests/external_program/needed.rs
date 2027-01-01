use crate::compiled::Workshop;
use crate::linked_file::Linker;

const LIBRARY: &str = "
int level_value;
__attribute__((constructor)) static void set(void) { level_value = 7; }
int extra(void) { return 1; }
";
const MAIN: &str = "
int extra(void);
int other(void) { return 2; }
int main(void) { return other(); }
";

#[test]
fn shared_library_that_is_newly_called_changes_the_root() {
	let workshop = Workshop::new();
	workshop.write("extra.c", LIBRARY);
	let library_option_list = ["-shared", "-fPIC", "-nostdlib", "extra.c", "-o"];
	workshop.run("cc", &[&library_option_list[..], &["libextra.so"]].concat());
	let library = workshop.path("libextra.so");
	let root = |linker: Linker, source: &str| {
		let main = workshop.compiled_c("main", source);
		let option_list = ["-pie", "--as-needed", library.to_str().unwrap()];
		linker.link(&[&main], &option_list).root()
	};
	let calling = MAIN.replace("return other()", "return extra()");

	for linker in Linker::ALL {
		assert_ne!(root(linker, MAIN), root(linker, &calling), "{linker:?}");
	}
}
