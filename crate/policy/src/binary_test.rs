use crate::is_binary;

#[test]
fn is_binary_looks_for_a_nul_in_the_first_8000_bytes() {
	let mut content = vec![b'a'; 9000];
	assert!(!is_binary(&content));
	content[8000] = 0;
	assert!(!is_binary(&content));
	content[7999] = 0;
	assert!(is_binary(&content));
}

#[test]
fn is_binary_reads_a_short_content_whole() {
	assert!(!is_binary(b""));
	assert!(!is_binary(b"a\xff\n"));
	assert!(is_binary(b"a\0"));
}
