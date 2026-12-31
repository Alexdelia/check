use crate::token_stream::TokenStream;

#[test]
fn large_text_is_read_word_by_word() {
	let text = "/// a\npub const A: [u32; 2] = [1, 2];\n".repeat(1000);
	let mut token_stream = TokenStream::new(&text);
	let mut count = 0_usize;
	while token_stream.next().is_some() {
		assert!(token_stream.waiting_list.len() <= 1);
		count = count.saturating_add(1);
	}
	assert_eq!(count, 16_000);
}

#[test]
fn group_ends_at_its_own_sign() {
	let mut token_stream = TokenStream::new("[a(b)] c] d");
	assert!(token_stream.takes("["));
	assert_eq!(token_stream.group().len(), 4);
	assert!(!token_stream.takes("c]"));
	token_stream.skip_group();
	assert!(token_stream.next().is_some_and(|token| token.is_word("d")));
	assert_eq!(token_stream.next(), None);
}
