use std::path::Path;

use crate::text_content::is_text;

fn holds_text(name: &str, content: &[u8]) -> bool {
	is_text(Path::new(name), content)
}

#[test]
fn text_is_utf_8_with_the_signs_a_text_holds() {
	for content in [
		b"".as_slice(),
		b"a\tb\n",
		b"a\r\nb\r\n",
		b"\xef\xbb\xbfa\n",
		"caf\u{e9} \u{2014} \u{1f600}\n".as_bytes(),
		b"\x07\x08\x0b\x0c\x1b[1mbold\x1b[0m\n",
	] {
		assert!(holds_text("a.txt", content), "{content:?}");
	}
}

#[test]
fn content_no_editor_wrote_is_not_text() {
	let late_nul = [vec![b'a'; 9000], vec![0]].concat();
	for content in [
		late_nul.as_slice(),
		b"caf\xe9\n",
		b"\xff\xfea\0\n\0",
		b"\xfe\xff\0a\0\n",
		b"\xff\xfe\x2d\x4e",
		b"\n\x05hello",
		b"a\x1a",
		b"a\x7f",
	] {
		assert!(!holds_text("a.txt", content), "{content:?}");
	}
}

#[test]
fn known_extension_or_signature_says_binary_whatever_follows() {
	for name in [
		"key.sig",
		"dir/logo.PDF",
		"pixel.ppm",
		"shot.snap.png",
		"sky.fits",
	] {
		assert!(!holds_text(name, b"plain words\n"), "{name}");
	}
	for content in [
		b"%PDF-1.4\n1 0 obj\n".as_slice(),
		b"!<arch>\nnote/           0  \n",
		b"# v2 git bundle\n",
		b"SIMPLE  =                    T",
	] {
		assert!(!holds_text("a", content), "{content:?}");
	}
	assert!(holds_text("pdf", b"plain words\n"));
	assert!(holds_text("a.pdf.txt", b"plain words\n"));
}
