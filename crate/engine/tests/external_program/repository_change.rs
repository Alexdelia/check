pub(crate) const QUESTION_LIST: [&str; 34] = [
	"blame -s a.txt",
	"branch --list",
	"branch --remotes",
	"cat-file -p HEAD",
	"check-ignore new.log",
	"config --get my.key",
	"describe --tags --always",
	"diff",
	"diff --cached",
	"diff --check",
	"diff --name-only origin/main...HEAD",
	"diff HEAD",
	"for-each-ref",
	"grep -n 1",
	"log --all --oneline",
	"log --oneline",
	"ls-files",
	"ls-files --others --exclude-standard",
	"ls-files --stage",
	"ls-files -v",
	"ls-tree -r HEAD",
	"merge-base HEAD origin/main",
	"reflog",
	"remote -v",
	"rev-list --count HEAD",
	"rev-parse --abbrev-ref HEAD",
	"rev-parse HEAD",
	"show HEAD:a.txt",
	"show-ref",
	"stash list",
	"status --porcelain",
	"status --porcelain --ignored",
	"submodule status",
	"tag --list",
];
pub(crate) const SHORT_QUESTION_LIST: [&str; 9] = [
	"branch --list",
	"describe --tags --always",
	"diff --cached",
	"log --oneline",
	"ls-files --others --exclude-standard",
	"rev-parse --abbrev-ref HEAD",
	"stash list",
	"status --porcelain",
	"tag --list",
];
pub(crate) const SHORT_LIST: [(&str, &str); 8] = [
	("commit", "git commit --quiet --message three"),
	("edit", "echo other >b.txt"),
	("gc", "git gc --quiet --prune=now"),
	("ignore", "echo '*.log' >>.git/info/exclude"),
	("stage", "git add new.log"),
	("stash", "git stash push --quiet"),
	("switch", "git switch --quiet --create feature"),
	("tag", "git tag v2"),
];
pub(crate) const WHOLE_LIST: [(&str, &str); 36] = [
	("add line", "echo more >>a.txt"),
	("amend", "git commit --quiet --amend --message again"),
	("assume unchanged", "echo 9 >b.txt; git update-index --assume-unchanged b.txt"),
	("branch", "git branch other"),
	("branch delete", "git branch --quiet --delete --force side"),
	("chmod", "chmod +x b.txt"),
	("commit", "git commit --quiet --message three"),
	("commit nothing", "git commit --quiet --allow-empty --only --message none"),
	("config", "git config my.key 2"),
	("delete", "rm b.txt"),
	("edit", "echo other >b.txt"),
	("fetch", "git fetch --quiet origin"),
	("fsmonitor", "git config core.fsmonitor ../bin/monitor; git status >/dev/null; echo 9 >b.txt"),
	("gc", "git gc --quiet --prune=now"),
	("ignore", "echo '*.log' >>.gitignore"),
	("ignore here", "echo '*.log' >>.git/info/exclude"),
	("merge", "git commit --quiet --message three; git merge --quiet --no-edit side"),
	("new file", "echo 1 >new"),
	("new folder", "mkdir -p d/e; echo 1 >d/e/new"),
	("pack", "git pack-refs --all"),
	("rebase", "git commit --quiet --message three; GIT_SEQUENCE_EDITOR='sed -i s/^pick/edit/' git rebase --quiet --interactive HEAD~1"),
	("remote", "git remote set-url origin elsewhere"),
	("rename", "git mv b.txt c.txt"),
	("repack", "git repack -a -d --quiet"),
	("reset", "git reset --quiet --hard HEAD~1"),
	("skip", "git update-index --skip-worktree b.txt"),
	("sparse", "git stash push --quiet; git sparse-checkout set --no-cone /a.txt /check.toml"),
	("stage", "git add new.log"),
	("stash", "git stash push --quiet"),
	("stash drop", "git stash drop --quiet"),
	("submodule", "git -C sub commit --quiet --allow-empty --message moved"),
	("switch", "git switch --quiet --create feature"),
	("tag", "git tag v2"),
	("tag delete", "git tag --delete v1"),
	("unstage", "git restore --staged a.txt"),
	("untracked cache", "git update-index --force-untracked-cache; git status >/dev/null; echo 1 >d2"),
];
pub(crate) const SETUP: &str = "
echo 1 >a.txt; echo 1 >b.txt; echo 1 >new.log
git add a.txt b.txt; git commit --quiet --message one
git tag v1; git branch side
git init --quiet --initial-branch=main ../far
git -C ../far commit --quiet --allow-empty --message far
git -c protocol.file.allow=always submodule --quiet add ../far sub
git commit --quiet --message two
git clone --quiet --bare . ../up
git remote add origin ../up; git push --quiet origin HEAD:main; git fetch --quiet
git clone --quiet ../up ../third
git -C ../third commit --quiet --allow-empty --message upstream
git -C ../third push --quiet origin HEAD:main
git config my.key 1
git switch --quiet side; echo 1 >side.txt; git add side.txt; git commit --quiet --message side
git switch --quiet topic
echo stashed >b.txt; git stash push --quiet
echo 2 >a.txt; git add a.txt
";
