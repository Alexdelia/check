use launcher::FileLimit;
use tokio::sync::Semaphore;
use trace::KEPT_FILE_COUNT;

use crate::open_file::OpenFileShare;

fn share(own: u64, job_count: u32, is_traced: bool) -> (usize, u32, usize) {
	let found = OpenFileShare::of(Some(FileLimit { command: 64, own }), job_count, is_traced);
	(found.check_count, found.job_count, found.kept_file)
}

#[test]
fn few_open_files_allow_few_checks_at_the_same_time() {
	assert_eq!(share(0x0001_0000, 64, true), (62_244, 64, 2_432));
	assert_eq!(share(1024, 8, true), (669, 8, 223));
	assert_eq!(share(1024, 64, true), (377, 38, 125));
	assert_eq!(share(256, 8, true), (93, 8, 31));
	assert_eq!(share(64, 8, true), (18, 1, 5));
	assert_eq!(share(1024, 64, false), (459, 64, 153));
	assert_eq!(share(64, 8, false), (14, 3, 4));
	assert_eq!(share(0, 0, true), (1, 1, 0));
	assert_eq!(
		OpenFileShare::of(None, 2, true),
		OpenFileShare {
			check_count: Semaphore::MAX_PERMITS,
			job_count: 2,
			kept_file: 2 * KEPT_FILE_COUNT,
		}
	);
}
