use std::path::PathBuf;

use crate::account_home;

const ACCOUNT_LIST: &[u8] =
	b"root:x:0:0:root:/root:/bin/sh\n\nbroken:x\nme:x:1000:100::/home/me\xff:/bin/sh\nno:x:7:7::none:";

#[test]
fn home_is_the_one_of_the_user_with_this_number() {
	assert_eq!(account_home(ACCOUNT_LIST, 0), Some(PathBuf::from("/root")));
	let odd = account_home(ACCOUNT_LIST, 1000).unwrap();
	assert_eq!(odd.as_os_str().as_encoded_bytes(), b"/home/me\xff");
	assert_eq!(account_home(ACCOUNT_LIST, 100), None);
	assert_eq!(account_home(ACCOUNT_LIST, 7), None);
}
