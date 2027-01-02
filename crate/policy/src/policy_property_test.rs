use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt as _;
use std::path::PathBuf;

use proptest::collection::vec;
use proptest::prelude::{Just, ProptestConfig, Strategy, any, prop_oneof, proptest};
use proptest::sample::select;

use crate::test_support::{policy_list, unmasked};
use crate::{FileState, Policy};

const BYTE_ORDER_MARK: &[u8] = b"\xef\xbb\xbf";
const CASE_COUNT: u32 = 48;
const FRAGMENT_LIST: [&str; 60] = [
	"\n",
	"\r\n",
	"\r",
	" ",
	"  ",
	"\t",
	"\0",
	"\\",
	"\\\n",
	"a",
	"r",
	"f",
	"t",
	"br#",
	"\"",
	"'",
	"\"\"\"",
	"'''",
	"''",
	"`",
	"$",
	"$(",
	"$((",
	"${",
	"(",
	"((",
	")",
	"[",
	"]",
	"{",
	"}",
	"<",
	"</",
	"/>",
	">",
	"<<",
	"<<E",
	"<<-'E'",
	"E\n",
	"|\n",
	">-\n",
	"- ",
	": ",
	":",
	";",
	",",
	"=~ ",
	"/",
	"//",
	"/*",
	"*/",
	"#",
	"TODO:",
	"https://x",
	"case ",
	"esac",
	"def ",
	"\u{e9}",
	"\u{feff}",
	"if (",
];
const MASKED_FRAGMENT_LIST: [&str; 10] = [
	"#[allow(",
	"cfg_attr(",
	"unsafe",
	"-----BEGIN ",
	"PRIVATE~ KEY",
	"<<<<<<< a\n",
	"=======\n",
	">>>>>>> a\n",
	"nodejs",
	"\u{2014}",
];
const SUFFIX_LIST: [&str; 14] = [
	"", ".bash", ".json", ".md", ".nix", ".py", ".rs", ".sh", ".toml", ".ts", ".tsx", ".yaml",
	".yml", ".js",
];

fn path() -> impl Strategy<Value = PathBuf> {
	(vec(any::<u8>(), 0..6), select(&SUFFIX_LIST[..])).prop_map(|(mut name, suffix)| {
		name.extend_from_slice(suffix.as_bytes());
		PathBuf::from(OsString::from_vec(name))
	})
}

fn fragment() -> impl Strategy<Value = Vec<u8>> {
	prop_oneof![
		8 => select(&FRAGMENT_LIST[..]).prop_map(|text| text.as_bytes().to_vec()),
		2 => select(&MASKED_FRAGMENT_LIST[..]).prop_map(|text| unmasked(text).into_bytes()),
		1 => vec(any::<u8>(), 0..4),
		1 => Just(b"\xff".to_vec()),
	]
}

fn content() -> impl Strategy<Value = Vec<u8>> {
	vec(fragment(), 0..40).prop_map(|fragment_list| fragment_list.concat())
}

fn config() -> ProptestConfig {
	ProptestConfig {
		cases: CASE_COUNT,
		failure_persistence: None,
		..ProptestConfig::default()
	}
}

proptest! {
	#![proptest_config(config())]

	#[test]
	fn judge_never_panics_and_points_inside_the_file(path in path(), content in content()) {
		let line_count = content.split(|byte| *byte == b'\n').count();
		for policy in policy_list() {
			for finding in policy.judge(&path, &content, &FileState::default()) {
				let line = finding.line.map_or(1, |line| usize::try_from(line).unwrap());
				assert!((1..=line_count).contains(&line), "{policy:?} {finding:?}");
				assert!(finding.column.is_none_or(|column| column > 0));
				assert!(!finding.message.is_empty() && !finding.message.contains('\n'));
			}
		}
	}

	#[test]
	fn a_byte_order_mark_stays_at_the_start(path in path(), content in content()) {
		let marked = [BYTE_ORDER_MARK, &content].concat();
		for policy in policy_list().into_iter().filter(|policy| *policy != Policy::ByteOrderMark) {
			if let Some(repaired) = policy.repair(&path, &marked, &FileState::default()) {
				assert!(repaired.starts_with(BYTE_ORDER_MARK), "{policy:?}");
			}
		}
	}

	#[test]
	fn repair_leaves_no_finding_and_is_idempotent(path in path(), content in content()) {
		let state = FileState::default();
		for policy in policy_list() {
			let repaired = policy.repair(&path, &content, &state);
			let goes_on = policy == Policy::Sorted && content.trim_ascii_end().ends_with(b"\\");
			let is_repairable = policy.repairs() && !policy.judge(&path, &content, &state).is_empty();
			assert!(
				repaired.is_some() == is_repairable || (goes_on && repaired.is_none()),
				"{policy:?}"
			);
			if let Some(clean) = repaired {
				assert_eq!(policy.judge(&path, &clean, &state), []);
				assert_eq!(policy.repair(&path, &clean, &state), None);
			}
		}
	}
}
