use crate::source_excerpt::source_excerpt;

#[test]
fn innermost_source_of_a_nix_trace_is_kept() {
	let trace = "error:\n       at /store/lib.nix:9:1:\n            8|\n            9| outer\n             | ^\n\n       error: undefined variable 'foo'\n       at /repo/flake.nix:12:3:\n           11| {\n           12|   foo\n             |   ^\n";
	assert_eq!(
		source_excerpt(trace),
		[
			"           11| {",
			"           12|   foo",
			"             |   ^"
		]
	);
}

#[test]
fn trace_without_source_has_no_excerpt() {
	for trace in ["error: cannot build it\nreason: 3 | 4\n", ""] {
		assert_eq!(source_excerpt(trace), [""; 0]);
	}
}
