use crate::test_support::bench::Bench;

fn based(setting: &str, file_list: &[(&str, &str)]) -> Bench {
	let mut bench = Bench::new(setting, file_list);
	bench.as_base();
	bench
}

#[test]
fn file_a_module_line_adds_is_in_scope() {
	let manifest = "[package]\nname = \"a\"\nedition = \"2021\"\n";
	let bench = based(
		"preset = [\"rustfmt\"]\n",
		&[
			("Cargo.toml", manifest),
			("src/lib.rs", ""),
			("src/old.rs", ""),
		],
	);
	assert_eq!(bench.outcome(), ["rustfmt skipped Untouched"]);
	bench.disk.write("src/lib.rs", "mod old;");
	assert_eq!(
		bench.outcome(),
		["rustfmt run src/lib.rs run src/old.rs: new"]
	);
}

#[test]
fn own_file_list_wins_over_the_modules() {
	let bench = based(
		"[check.rustfmt]\nfile = [\"*.rs\"]\n",
		&[
			(
				"Cargo.toml",
				"[package]\nname = \"a\"\nedition = \"2021\"\n",
			),
			("src/lib.rs", ""),
			("src/old.rs", ""),
		],
	);
	bench.disk.write("src/old.rs", "fn old() {}");
	assert_eq!(bench.outcome(), ["rustfmt run src/old.rs: new"]);
}

#[test]
fn file_no_module_names_is_not_formatted() {
	let bench = based(
		"preset = [\"rustfmt\"]\n",
		&[
			(
				"Cargo.toml",
				"[package]\nname = \"a\"\nedition = \"2021\"\n",
			),
			("src/lib.rs", ""),
			("src/old.rs", ""),
		],
	);
	bench.disk.write("src/old.rs", "fn old() {}");
	assert_eq!(bench.outcome(), ["rustfmt skipped Untouched"]);
}
