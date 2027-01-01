use crate::test_support::sample;
use crate::{ToolText, Unread, unread};

fn unread_of(text: &[u8]) -> Option<Unread> {
	unread(&ToolText::new(text.to_vec(), Vec::new()))
}

#[test]
fn known_document_holds_findings() {
	assert_eq!(
		unread_of(sample::HADOLINT_SARIF),
		Some(Unread {
			count: 3,
			has_error: false,
			parser: "sarif",
		})
	);
	assert_eq!(
		unread_of(b"ok\n::error file=a::one\n::warning::two\n::notice::three\n"),
		Some(Unread {
			count: 2,
			has_error: true,
			parser: "github",
		})
	);
}

#[test]
fn other_output_is_no_document() {
	for text in [
		&b"a.c:1:2: error: odd\n"[..],
		b"::notice::only told\n",
		b"{\"runs\": []}\n",
		b"{\"runs\": 3}\n",
		b"not ok 1 - a\n",
		b"",
	] {
		assert_eq!(unread_of(text), None);
	}
}
