use crate::{PushUpdate, push_update_list};

const ONE: &str = "1111111111111111111111111111111111111111";
const TWO: &str = "2222222222222222222222222222222222222222";
const ZERO: &str = "0000000000000000000000000000000000000000";

fn update(local_ref: &str, local_id: &str, remote_ref: &str, remote_id: &str) -> PushUpdate {
	PushUpdate {
		local_id: local_id.to_owned(),
		local_ref: local_ref.to_owned(),
		remote_id: remote_id.to_owned(),
		remote_ref: remote_ref.to_owned(),
	}
}

#[test]
fn empty_input_is_nothing_to_push() {
	assert_eq!(push_update_list(b"").unwrap(), []);
}

#[test]
fn every_line_is_read_whatever_its_local_ref() {
	let stdin = format!(
		"refs/heads/main {TWO} refs/heads/main {ONE}\n\
		HEAD~1 {ONE} refs/heads/other {ZERO}\n\
		:/fix a bug {ONE} refs/heads/fix {ZERO}\n\
		(delete) {ZERO} refs/heads/gone {TWO}\n"
	);
	let expected = [
		update("refs/heads/main", TWO, "refs/heads/main", ONE),
		update("HEAD~1", ONE, "refs/heads/other", ZERO),
		update(":/fix a bug", ONE, "refs/heads/fix", ZERO),
		update("(delete)", ZERO, "refs/heads/gone", TWO),
	];
	assert_eq!(push_update_list(stdin.as_bytes()).unwrap(), expected);
	assert_eq!(
		push_update_list(stdin.trim_end().as_bytes()).unwrap(),
		expected
	);
	assert_eq!(
		expected.map(|line| (line.is_deletion(), line.is_new())),
		[(false, false), (false, true), (false, true), (true, false)]
	);
}

#[test]
fn zero_id_has_any_length_and_sha256_is_read() {
	let long = "a".repeat(64);
	for zero in ["0".to_owned(), "0".repeat(64)] {
		let stdin = format!("main {long} refs/heads/main {zero}\n");
		let update_list = push_update_list(stdin.as_bytes()).unwrap();
		assert!(update_list[0].is_new());
		assert!(!update_list[0].is_deletion());
		assert_eq!(update_list[0].local_id, long);
	}
}

#[test]
fn ref_out_of_utf8_keeps_its_ids() {
	let stdin = [
		b"refs/heads/\xff ".as_slice(),
		ONE.as_bytes(),
		b" refs/heads/\xff ",
		TWO.as_bytes(),
		b"\n",
	]
	.concat();
	assert_eq!(
		push_update_list(&stdin).unwrap(),
		[update(
			"refs/heads/\u{fffd}",
			ONE,
			"refs/heads/\u{fffd}",
			TWO
		)]
	);
}

#[test]
fn garbage_is_an_error_quoting_the_line() {
	let garbage_list = [
		String::new(),
		"nonsense".to_owned(),
		format!("{ONE} refs/heads/main {TWO}"),
		format!(" {ONE} refs/heads/main {TWO}"),
		format!("main {ONE}  {TWO}"),
		format!("main {ONE} refs/heads/main 1234"),
		format!("main 1234 refs/heads/main {TWO}"),
		format!("main {bad} refs/heads/main {TWO}", bad = "g".repeat(40)),
		format!("main {ONE} refs/heads/main {TWO} "),
	];
	for garbage in garbage_list {
		let stdin = format!("main {ONE} refs/heads/main {ZERO}\n{garbage}\n");
		assert_eq!(
			push_update_list(stdin.as_bytes()).unwrap_err().message,
			format!(
				"pre-push stdin: not a '<local ref> <local id> <remote ref> <remote id>' line: '{garbage}'"
			)
		);
	}
}

#[test]
fn control_character_of_a_garbage_line_is_escaped() {
	let message = push_update_list(b"\x1b[31m\n").unwrap_err().message;
	assert!(message.ends_with("'\\u{1b}[31m'"), "{message}");
}

#[test]
fn update_is_serialized_by_field() {
	assert_eq!(
		serde_json::to_value(update("a", "1", "b", "2")).unwrap(),
		serde_json::json!({
			"local_id": "1",
			"local_ref": "a",
			"remote_id": "2",
			"remote_ref": "b",
		})
	);
}
