use crate::machine_load::told_load;

#[test]
fn load_is_told_beside_the_processors() {
	assert_eq!(
		told_load("31.20 20.00 9.01 2/900 77\n", 8).as_deref(),
		Some("load 31 on 8 processors")
	);
	assert_eq!(told_load("", 8), None);
}
