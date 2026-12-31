last=$HOME/.cache/last
folder=$PWD
target=worktree
case "$*" in
"hook install")
	printf "#!%s\nexec %s --staged --json >/dev/null\n" "$BASH" "$0" >.git/hooks/pre-commit
	chmod +x .git/hooks/pre-commit
	exit 0
	;;
init)
	printf "written by init\n" >check.toml
	exit 0
	;;
"report --json")
	cat "$last"
	exit 0
	;;
*--staged*) target=index ;;
esac
work=$(mktemp -d)
log=$work/suite.log
if [[ $target == index ]]; then
	folder=$work/index
	mkdir "$folder"
	git checkout-index --all --prefix="$folder/"
	cp .env "$folder/"
fi
status=passed
passed=true
argument=()
[[ $(<"$folder/check.toml") == short ]] && argument=(short)
(cd "$folder" && bash suite.sh "${argument[@]}") >"$log" 2>&1 || {
	status=failed
	passed=false
}
: trick
printf '{"passed":%s,"error":null,"check":[{"name":"suite","status":"%s","cached":false,"finding":[],"log":"%s","message":null,"reason":null,"unit":{"run":1,"total":1}}]}\n' "$passed" "$status" "$log" >"$work/answer"
cp "$work/answer" "$last"
cat "$work/answer"
[[ $passed == true ]]
