source part/sum.sh
source part/text.sh
source ./.env
red=0
number=0
ok() {
	number=$((number + 1))
	if [[ $2 == "$3" ]]; then
		echo "ok $number $1"
	else
		echo "not ok $number $1"
		red=1
	fi
}
sorted=$(printf "b\na\n" | sort)
ok "sum of two" "$(sum 1 2)" 3
ok "larger first" "$(larger 5 2)" 5
ok "larger last" "$(larger 2 5)" 5
if [[ ${1:-} != short ]]; then
	ok "greeting text" "$greeting" hello
	ok "count of all" "$count" 3
fi
ok "mode from file" "$mode" plain
ok "sorted" "$sorted" $'a\nb'
exit "$red"
