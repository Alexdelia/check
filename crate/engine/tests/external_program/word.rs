use crate::project::Project;

const SETTING: &str =
	"[check.word]\ncommand = [\"word\"]\nfile = [\"*.txt\"]\ninput = []\nparser = \"gcc\"\n";
const TOOL: &str = r#"
echo run >>"$top/word.log"
status=0
for file in "$@"; do
	number=0
	while IFS= read -r line; do
		number=$((number + 1))
		if [[ $line == *bad* ]]; then
			echo "$file:$number:1: error: bad word"
			status=1
		fi
	done <"$file"
done
exit $status
"#;

pub(crate) fn word_project() -> Project {
	let project = Project::new(SETTING);
	project.tool("word", TOOL);
	project
}
