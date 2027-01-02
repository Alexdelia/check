use crate::own_link::{LinkWay, OwnLinkMap};
use crate::path_log::Landing;

fn way(end: &str, link_list: &[&str]) -> LinkWay {
	LinkWay {
		end: end.as_bytes().to_vec(),
		link_list: link_list
			.iter()
			.map(|link| link.as_bytes().to_vec())
			.collect(),
	}
}

fn way_of(map: &OwnLinkMap, path: &str) -> LinkWay {
	map.way(path.as_bytes().to_vec(), true)
}

fn map(link_list: &[(&str, &str)]) -> OwnLinkMap {
	let mut map = OwnLinkMap::default();
	for (link, target) in link_list {
		map.add(link.as_bytes().to_vec(), target.as_bytes().to_vec());
	}
	map
}

#[test]
fn way_names_each_link_it_goes_through() {
	let map = map(&[("/a/one", "two"), ("/a/two", "/data"), ("/a/self", "self")]);
	assert_eq!(
		way_of(&map, "/a/one/file"),
		way("/data/file", &["/a/one", "/a/two"])
	);
	assert_eq!(way_of(&map, "/a/other"), way("/a/other", &[]));
	assert_eq!(way_of(&map, "/a/onemore"), way("/a/onemore", &[]));
	assert_eq!(map.way(b"/a/two".to_vec(), false), way("/a/two", &[]));
	assert_eq!(way_of(&map, "/a/self").end, b"/a/self");
}

#[test]
fn link_moves_with_its_folder() {
	let link_list = [("/a/in/link", "/data"), ("/ab", "/other")];
	let mut moved = map(&link_list);
	moved.rename(b"/a", b"/c", Landing::Fresh);
	assert_eq!(way_of(&moved, "/c/in/link/x").end, b"/data/x");
	assert_eq!(way_of(&moved, "/a/in/link/x").end, b"/a/in/link/x");
	assert_eq!(way_of(&moved, "/ab/x").end, b"/other/x");
	let mut exchanged = map(&link_list);
	exchanged.rename(b"/a/in/link", b"/ab", Landing::Exchange);
	assert_eq!(way_of(&exchanged, "/ab/x").end, b"/data/x");
	assert_eq!(way_of(&exchanged, "/a/in/link/x").end, b"/other/x");
	let mut replaced = map(&link_list);
	replaced.rename(b"/ab", b"/a/in/link", Landing::Replace);
	assert_eq!(way_of(&replaced, "/a/in/link/x").end, b"/other/x");
	assert_eq!(way_of(&replaced, "/ab/x").end, b"/ab/x");
}
