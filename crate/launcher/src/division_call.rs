use crate::call::Call;
use crate::deed::{Deed, ProcessFlag};

pub(crate) static DIVISION_LIST: [Call; 2] = [
	Call::new(
		"clone",
		[56, 220, 120],
		Deed::NewProcess(ProcessFlag::Argument(0)),
	),
	Call::new(
		"clone3",
		[435; 3],
		Deed::NewProcess(ProcessFlag::Structure(0)),
	),
];
