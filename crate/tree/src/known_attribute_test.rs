use std::fs::{self, File};

use crate::test_support::{KnownWorktree, Repository};

fn with_index_of_the_second_of_its_file() -> KnownWorktree {
	let known = KnownWorktree::of(Repository::with_user_config());
	let repository = &known.repository;
	repository.write(".gitattributes", "*.bat text eol=crlf\n");
	repository.write("folder/a.bat", "one\r\n");
	repository.write("folder/b.txt", "two");
	repository.commit("first");
	let written = fs::metadata(repository.path("folder/b.txt"))
		.unwrap()
		.modified()
		.unwrap();
	File::options()
		.write(true)
		.open(repository.path(".git/index"))
		.unwrap()
		.set_modified(written)
		.unwrap();
	known.agree("clean");
	known
}

#[test]
fn file_of_the_second_of_the_index_is_decided_once() {
	let known = with_index_of_the_second_of_its_file();
	assert_eq!(known.command_list(|| {}), [""; 0]);
}

#[test]
fn attribute_file_of_the_tree_changes() {
	let known = with_index_of_the_second_of_its_file();
	let repository = &known.repository;
	repository.write(".gitattributes", "*.bat -text\n");
	known.agree("edited");
	repository.write("folder/.gitattributes", "*.bat text eol=crlf\n");
	known.agree("another one beside the file");
	fs::remove_file(repository.path("folder/.gitattributes")).unwrap();
	known.agree("and gone");
	repository.write(".gitattributes", "*.bat text eol=crlf\n");
	known.agree("put back");
	fs::remove_file(repository.path(".gitattributes")).unwrap();
	known.agree("only in the index");
}

#[test]
fn attribute_file_outside_of_the_tree_changes() {
	let known = with_index_of_the_second_of_its_file();
	let repository = &known.repository;
	let by_user = repository.outside("config/git/attributes");
	fs::remove_file(repository.path(".gitattributes")).unwrap();
	repository.run(&["rm", "--quiet", "--cached", ".gitattributes"]);
	fs::create_dir_all(by_user.parent().unwrap()).unwrap();
	fs::write(&by_user, "*.bat text eol=crlf\n").unwrap();
	known.agree("of the user");
	fs::write(&by_user, "*.bat -text\n").unwrap();
	known.agree("of the user, edited");
	repository.write(".git/info/attributes", "*.bat text eol=crlf\n");
	known.agree("of the repository");
	repository.write(".git/info/attributes", "*.bat -text\n");
	known.agree("of the repository, edited");
	repository.write("other", "*.bat text eol=crlf\n");
	fs::remove_file(repository.path(".git/info/attributes")).unwrap();
	repository.run(&["config", "core.attributesFile", "other"]);
	known.agree("named by a setting");
	repository.write("other", "*.bat -text\n");
	known.agree("named by a setting, edited");
}
