use setting::preset_list;

use crate::program_origin;

#[test]
fn every_program_of_a_preset_has_an_origin() {
	for preset in preset_list() {
		if let Some(program) = preset.program {
			assert!(program_origin(program).is_some(), "{program}");
		}
	}
	assert_eq!(program_origin("own-tool"), None);
}
