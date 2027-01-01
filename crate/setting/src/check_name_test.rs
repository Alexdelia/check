use crate::check_name::name_error;

#[test]
fn valid_name() {
	for name in ["a", "0", "clippy-lib", "a.b_c-1", &"a".repeat(64)] {
		assert_eq!(name_error(name), None, "{name}");
	}
}

#[test]
fn invalid_name() {
	for name in [
		"",
		"-a",
		".a",
		"_a",
		"A",
		"a b",
		"a/b",
		"\u{e9}",
		&"a".repeat(65),
	] {
		assert!(name_error(name).is_some(), "{name}");
	}
}

#[test]
fn every_command_is_reserved() {
	let reserved = "audit cache config completion doctor exec explain fix help hook init list log plan replay report run schema shell status target-runner";
	for name in reserved.split(' ') {
		assert!(name_error(name).unwrap().contains("is a command"), "{name}");
	}
}
