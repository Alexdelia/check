use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt as _;

use tempfile::TempDir;

use crate::test_support::{Sandbox, with_plain_place};
use crate::{Access, RecordedInput, Trace};

#[test]
fn stored_text_is_compact_and_keeps_its_order() {
	let sandbox = Sandbox::new();
	sandbox.write("source/a", "1");
	sandbox.write("source/b", "2");
	sandbox.write("source/output", "");
	sandbox.link("source/a", "link");
	sandbox.folder("empty");
	let input_list = [
		("source", Access::List),
		("source/b", Access::Read),
		("link", Access::Stat),
		("empty", Access::Stat),
		("none", Access::Absent),
	];
	let recorded = sandbox.record_with_output(&input_list, &["source/output"]);
	let text = serde_json::to_string(&recorded).unwrap();
	let hash = |byte_list: &[u8]| once::ContentHash::of(byte_list).to_string();
	assert_eq!(
		text,
		format!(
			concat!(
				r#"{{"environment":{{"input":{{}},"link":{{}},"own":{{}},"root":"{root}"}},"#,
				r#""tree":{{"input":{{"path":{{"absent":{{"":{{"none":"absent"}}}},"#,
				r#""list":{{"":{{"source":{{"listing":{{"known":"{listing}","whole":"{listing}"}}}}}}}},"#,
				r#""read":{{"source/":{{"b":{{"content":"{two}"}}}}}},"#,
				r#""stat":{{"":{{"empty":"folder","link":{{"content":"{one}"}}}},"#,
				r#""source/":{{"a":{{"content":"{one}"}}}}}}}}}},"#,
				r#""link":{{"path":{{"":{{"link":"source/a"}}}}}},"#,
				r#""own":{{"source/":["output"]}},"root":"{root}"}}}}"#,
			),
			listing = hash(b"a\0fb\0f"),
			one = hash(b"1"),
			root = sandbox.path("").parent().unwrap().join("root").display(),
			two = hash(b"2"),
		)
	);
	let again: RecordedInput = serde_json::from_str(&text).unwrap();
	assert_eq!(again, recorded);
}

#[test]
fn any_byte_of_a_path_survives() {
	let folder = TempDir::new().unwrap();
	let top = folder.path().canonicalize().unwrap();
	let mut access_map = BTreeMap::new();
	for name in [
		b"\xff\xfe\"bad\\".as_slice(),
		b"new\nline",
		b"\xc3\xa9",
		b"\xc3",
		b"dir\xff",
	] {
		let path = top.join(OsStr::from_bytes(name));
		fs::write(&path, "").unwrap();
		let _: Option<Access> = access_map.insert(path, Access::Read);
	}
	let _: Option<Access> =
		access_map.insert(top.join(OsStr::from_bytes(b"none\0ff")), Access::Absent);
	let trace = Trace {
		access_map,
		..Trace::default()
	};
	let recorded = with_plain_place(&top, |place| RecordedInput::new(&trace, place));
	assert!(recorded.is_ok(), "{recorded:?}");
	let whole = recorded.unwrap();
	let text = serde_json::to_string(&whole).unwrap();
	assert_eq!(serde_json::from_str::<RecordedInput>(&text).unwrap(), whole);
}

#[test]
fn look_outside_the_root_survives() {
	let sandbox = Sandbox::new();
	sandbox.write("../plain", "1");
	sandbox.write("../program", "1");
	sandbox.mode("../program", 0o755);
	let recorded = sandbox.record(&[("../plain", Access::Stat), ("../program", Access::Stat)]);
	let text = serde_json::to_string(&recorded).unwrap();
	assert_eq!(
		serde_json::from_str::<RecordedInput>(&text).unwrap(),
		recorded
	);
}

#[test]
fn damaged_text_is_refused() {
	let part = r#"{"input":{},"link":{},"own":{},"root":""}"#;
	let whole = |tree: &str| format!(r#"{{"environment":{part},"tree":{tree}}}"#);
	drop(serde_json::from_str::<RecordedInput>(&whole(part)).unwrap());
	for text in [
		"{}",
		r#"{"input":{},"link":{},"own":{},"root":"","more":1}"#,
		r#"{"input":{"file":{"read":{"":{"a":"folder"}}}},"link":{},"own":{},"root":""}"#,
		r#"{"input":{"path":{"read":{"":{"\u0000z":"folder"}}}},"link":{},"own":{},"root":""}"#,
		r#"{"input":{"path":{"read":{"":{"\u0000zz":"folder"}}}},"link":{},"own":{},"root":""}"#,
		r#"{"input":{},"link":{"path":{"":{"a":"b"}}},"own":{},"root":""}"#,
		r#"{"input":{},"link":{"path":{"":{"a":"\u0000"}}},"own":{},"root":""}"#,
		r#"{"input":{},"link":{},"own":{"":["\u00001"]},"root":""}"#,
	]
	.into_iter()
	.map(whole)
	.chain([
		part.to_owned(),
		format!(r#"{{"environment":{part},"more":1,"tree":{part}}}"#),
	]) {
		assert!(
			serde_json::from_str::<RecordedInput>(&text).is_err(),
			"{text}"
		);
	}
}
