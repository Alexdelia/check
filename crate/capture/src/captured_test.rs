use crate::Captured;

fn captured(code: Option<i32>) -> Captured {
	Captured {
		code,
		stderr: b"fatal: no\n".to_vec(),
		stdout: b" main\n".to_vec(),
	}
}

#[test]
fn text_is_trimmed() {
	let output = captured(Some(0_i32));
	assert_eq!(output.text(), "main");
	assert_eq!(output.error_text(), "fatal: no");
}

#[test]
fn only_exit_0_passed() {
	assert!(captured(Some(0_i32)).passed());
	assert!(!captured(Some(1_i32)).passed());
	assert!(!captured(None).passed());
}
