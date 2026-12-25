use std::path::{Path, PathBuf};

use proptest::collection::vec;
use proptest::prelude::{ProptestConfig, any, proptest};
use proptest::sample::{Index, select};
use proptest::strategy::Strategy;

use crate::byte_path::path_buf;
use crate::test_support::{descriptor, quoted};
use crate::{Access, Trace};

const LINE_LIST: &[&str] = &[
	"1 openat(AT_FDCWD</t>, \"sub dir/\\303\\251\\\"q.txt\", O_RDONLY) = 3</t/sub dir/\\303\\251\\\"q.txt>\n",
	"1 clone3({flags=CLONE_FS, cgroup=3</a>}, 88) = 2\n",
	"2 rename(\"a\", \"b\") = 0\n",
	"2 connect(3<socket:[1]>, {sa_family=AF_UNIX, sun_path=@\"x\"}, 110) = 0\n",
	"2 connect(3<socket:[1]>, {sa_family=AF_INET6, inet_pton(AF_INET6, \"::1\"}, 110) = 0\n",
	"1 symlink(\"a\", \"b\") = 0\n",
];

fn joined(piece_list: &[&[u8]]) -> Vec<u8> {
	piece_list.concat()
}

fn name() -> impl Strategy<Value = Vec<u8>> {
	vec(1_u8..=255, 1..40).prop_filter("1 plain name", |name| {
		!name.contains(&b'/') && !matches!(name.as_slice(), b"." | b"..")
	})
}

fn path_list(trace: &Trace) -> Vec<(PathBuf, Access)> {
	trace.access_map.clone().into_iter().collect()
}

proptest! {
	#![proptest_config(ProptestConfig { cases: 64, failure_persistence: None, ..ProptestConfig::default() })]

	#[test]
	fn arbitrary_byte_never_panics(text in vec(any::<u8>(), 0..300)) {
		drop(Trace::read(text.as_slice(), Path::new("/work")));
	}

	#[test]
	fn damaged_line_never_panics(
		line in select(LINE_LIST),
		cut in any::<Index>(),
		noise in vec(any::<u8>(), 0..4),
	) {
		let (before, after) = line.as_bytes().split_at(cut.index(line.len()));
		drop(Trace::read(joined(&[before, &noise, after]).as_slice(), Path::new("/work")));
		drop(Trace::read(joined(&[before, b"\n", after]).as_slice(), Path::new("/work")));
	}

	#[test]
	fn path_of_any_byte_comes_back_identical(folder in name(), file in name()) {
		let whole = joined(&[b"/", &folder, b"/", &file]);
		let printed_folder = descriptor(&joined(&[b"/", &folder]));
		let text = joined(&[
			b"1 openat(AT_FDCWD<", &printed_folder, b">, ", &quoted(&file),
			b", O_RDONLY) = 3<", &descriptor(&whole), b">\n",
			b"1 getdents64(4<", &printed_folder, b">, 0x1, 32768) = 80\n",
			b"1 +++ exited with 0 +++\n",
		]);
		let trace = Trace::read(text.as_slice(), Path::new("/work")).unwrap();
		assert_eq!(
			path_list(&trace),
			[
				(path_buf(joined(&[b"/", &folder])), Access::List),
				(path_buf(whole), Access::Read),
			]
		);
	}
}
