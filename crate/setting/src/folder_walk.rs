const EXAMPLE_START_LIST: [&[u8]; 2] = [b"///", b"//!"];
const WALK_LIST: [&str; 5] = ["WalkBuilder", "WalkDir", "glob(", "read_dir", "walkdir"];

pub(crate) fn walks_folder(line: &[u8]) -> bool {
	WALK_LIST.iter().any(|walk| {
		line.windows(walk.len())
			.any(|window| window == walk.as_bytes())
	})
}

pub(crate) fn walks_folder_in_example(content: &[u8]) -> bool {
	content
		.split(|&byte| byte == b'\n')
		.map(<[u8]>::trim_ascii_start)
		.filter(|line| {
			EXAMPLE_START_LIST
				.iter()
				.any(|start| line.starts_with(start))
		})
		.any(walks_folder)
}
