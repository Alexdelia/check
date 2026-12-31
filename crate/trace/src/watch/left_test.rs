use rustix::process::getsid;

use crate::watch::left::Household;

const COMMAND: u32 = 1;

#[test]
fn process_without_the_filter_is_not_of_the_command() {
	let mut household = Household::new(COMMAND);
	let session = getsid(None).unwrap().as_raw_nonzero().get();
	household.add_session(session.cast_unsigned());
	assert_eq!(household.left_list(), Vec::<u32>::new());
}
