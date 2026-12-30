use tokio::sync::Semaphore;

use crate::open_file::{OpenFileShare, open_file_limit, soft_limit};

fn share(limit: u32, job_count: u32) -> (usize, u32) {
	let found = OpenFileShare::of(Some(limit), job_count);
	(found.check_count, found.job_count)
}

#[test]
fn limit_is_the_soft_one() {
	let text = "Limit                     Soft Limit           Hard Limit           Units     \n\
		Max processes             1                    2                    processes \n\
		Max open files            1024                 524288               files     \n";
	assert_eq!(soft_limit(text), Some(1024));
	assert_eq!(
		soft_limit("Max open files  unlimited  unlimited  files"),
		None
	);
	assert_eq!(soft_limit(""), None);
	assert!(open_file_limit().is_some());
}

#[test]
fn few_open_files_allow_few_checks_at_the_same_time() {
	assert_eq!(share(1024, 8), (952, 8));
	assert_eq!(share(64, 8), (22, 3));
	assert_eq!(share(32, 8), (2, 1));
	assert_eq!(share(0, 0), (1, 1));
	assert_eq!(
		OpenFileShare::of(None, 8),
		OpenFileShare {
			check_count: Semaphore::MAX_PERMITS,
			job_count: 8,
		}
	);
}
