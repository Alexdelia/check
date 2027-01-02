use app::Exit;

use crate::worse_exit::worse_exit;

#[test]
fn first_exit_of_the_table_wins_whatever_the_order() {
	let order = [
		Exit::signaled(15),
		Exit::Usage,
		Exit::Config,
		Exit::CantCreate,
		Exit::IoError,
		Exit::Code(1),
		Exit::Unavailable,
		Exit::OsError,
		Exit::TempFail,
		Exit::Ok,
	];
	for (position, first) in order.iter().enumerate() {
		for second in order.iter().skip(position) {
			assert_eq!(worse_exit(*first, *second), *first, "{first:?} {second:?}");
			assert_eq!(worse_exit(*second, *first), *first, "{second:?} {first:?}");
		}
	}
}
