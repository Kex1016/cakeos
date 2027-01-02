# git for the programs that look into a folder by themselves: Tab completion and the prompt. git
# obeys the folder it runs in: an unpacked archive could start programs through its config,
# hooks, filters, remotes or aliases. Looking is not running, so nothing of the folder's runs
# from here. Never put it in front of the shell's own git.
# GIT and FALSE are set by the Nix file that wraps it.

# A folder's names (remotes, branches, submodule addresses, the words of an alias) end up as
# arguments, and one that starts with a dash is an option: some write files or start programs. So
# only what carapace, gh and starship pass is let through, spelled the way they pass it. The git
# underneath also takes shortened options, which a list of what is refused would miss.
refuse() {
    echo "git: not run for Tab or the prompt: $1" >&2
    exit 1
}

# git's own options, up to the command: they say which repository is meant.
global=()
while (($#)); do
    case $1 in
        -C | --git-dir | --work-tree)
            (($# > 1)) || refuse "an option without its value"
            global+=("$1" "$2")
            shift 2
            ;;
        # The names of the git-* commands on PATH: printed at once, and no config is asked.
        --list-cmds=others) exec "$GIT" "${global[@]}" "$1" ;;
        --git-dir=* | --work-tree=* | --no-pager | --no-optional-locks | --literal-pathspecs)
            global+=("$1")
            shift
            ;;
        -c)
            # This beats the settings below, so only what starship and gh set.
            case ${2-} in
                core.fsmonitor= | core.fsmonitor=false | log.ShowSignature=false) global+=("$1" "$2") ;;
                # starship repeats a folder's "true", which starts git's file watcher: a
                # process that outlives the prompt. Looking starts nothing.
                core.fsmonitor=true) global+=("$1" core.fsmonitor=false) ;;
                *) refuse "a setting on the command line" ;;
            esac
            shift 2
            ;;
        -*) refuse "an option before the command" ;;
        *) break ;;
    esac
done
(($#)) || exec "$GIT" "${global[@]}"
command=$1
shift

# The command's options, and what is left when they are taken away.
args=("$@")
positional=()
reading="" # config is asked, not told
end=0 # where "--" stands, or the end
while ((end < ${#args[@]})); do
    arg=${args[end]}
    case $arg in
        -- | --end-of-options) break ;;
        -*)
            case "$command $arg" in
                # These take the next argument as their value.
                "branch --format" | "tag --format" | "log --max-count" | "ls-files --exclude" | \
                    "ls-files --exclude-from" | "ls-files --exclude-per-directory" | "ls-files --with-tree")
                    ((++end < ${#args[@]})) || refuse "an option without its value"
                    ;;
                "branch --show-current" | "branch --remote" | "branch --remotes" | "branch --format="*) ;;
                "shortlog --summary" | "shortlog --email" | "shortlog --committer") ;;
                "diff --name-status" | "diff --cached" | "diff --shortstat" | "diff --ignore-submodules") ;;
                "diff-tree --name-only" | "diff-tree --no-commit-id" | "diff-tree -r") ;;
                "log -g" | "log --all" | "log --no-merges" | "log --no-notes" | "log --first-parent" | \
                    "log --pretty="* | "log --exclude=refs/notes/*") ;;
                "show -s" | "show --pretty="* | "reflog --format="*) ;;
                "status --porcelain" | "status --porcelain=2" | "status --branch" | "status --ignored" | \
                    "status --untracked-files=no" | "status --ignore-submodules=dirty" | \
                    "status --ignore-submodules=untracked") ;;
                "ls-remote --refs" | "ls-remote --tags" | "ls-remote --heads") ;;
                "ls-tree --name-only" | "ls-tree --full-tree" | "ls-tree -d") ;;
                "ls-files --cached" | "ls-files --deleted" | "ls-files --directory" | "ls-files --empty-directory" | \
                    "ls-files --error-unmatch" | "ls-files --exclude-standard" | "ls-files --ignored" | \
                    "ls-files --killed" | "ls-files --modified" | "ls-files --others" | \
                    "ls-files --recurse-submodules" | "ls-files --resolve-undo" | "ls-files --sparse" | \
                    "ls-files --unmerged") ;;
                "config --get" | "config --get-regexp" | "config --list") reading=1 ;;
                "config --name-only" | "config --show-scope" | "config --global" | "config -z") ;;
                "remote -v" | "remote --verbose") ;;
                "rev-parse --show-toplevel" | "rev-parse --verify" | "rev-parse --quiet" | \
                    "rev-parse --is-inside-work-tree" | "rev-parse --git-dir" | "rev-parse --git-common-dir" | \
                    "rev-parse --abbrev-ref" | "rev-parse --symbolic-full-name") ;;
                "rev-list --left-right" | "rev-list --count" | "for-each-ref --format="*) ;;
                "symbolic-ref --quiet" | "symbolic-ref --short" | "show-ref --verify") ;;
                "cherry --abbrev" | "cherry --verbose") ;;
                "help --config" | "help --developer-interfaces" | "var -l") ;;
                *) refuse "an option it does not pass" ;;
            esac
            ;;
        *) positional+=("$arg") ;;
    esac
    ((++end))
done
positional+=("${args[@]:end+1}")

# And no command that would make, change or delete anything, or open a manual.
count=${#positional[@]}
first=${positional[0]-}
case $command in
    diff | diff-tree | log | show | shortlog | status | ls-files | ls-tree | ls-remote | rev-parse | \
        rev-list | for-each-ref | show-ref | cherry) ;;
    branch | tag | var | help | submodule) ((count == 0)) ;;
    remote) [[ $count == 0 || $count/$first == 2/get-url ]] ;;
    stash | notes | worktree) [[ $count/$first == 1/list ]] ;;
    bundle) [[ $count/$first == 2/list-heads ]] ;;
    reflog) [[ $count == 0 || $count/$first == 1/HEAD ]] ;;
    symbolic-ref) ((count == 1)) ;;
    # Without --get or --list a second word is a value to write, and one word without a dot
    # is a thing to do, such as "edit".
    config) [[ $reading && $count -le 2 || $count == 1 && $first == *.* ]] ;;
    *) false ;;
esac || refuse "a command it does not run"

# Settings from the environment win over every config file, submodules' included.
count=${GIT_CONFIG_COUNT:-0}
override() {
    export "GIT_CONFIG_KEY_$count=$1" "GIT_CONFIG_VALUE_$count=$2"
    count=$((count + 1))
    export GIT_CONFIG_COUNT=$count
}

# An answer of git's that is read here ends in this, and only when git succeeded: without it
# nothing is done with what came before.
answer() {
    "$GIT" "${global[@]}" "$@" && printf 'end\0end\0'
}

# carapace puts a folder's alias in front of what was typed and completes that line, so it only
# gets the aliases of one plain word: a second word can name a program to complete, and an
# option can write a file. The user's own aliases are all passed on.
if [[ $command == config && " $* " == *" --get-regexp "*alias* ]]; then
    declare -A alias=()
    scopes=() keys=() values=()
    complete=""
    while IFS= read -r -d '' scope && IFS= read -r -d '' entry; do
        if [[ $scope == end ]]; then
            complete=1
            continue
        fi
        ((${#keys[@]} < 20000)) || refuse "a config too big to go through"
        key=${entry%%$'\n'*}
        value=${entry#"$key"}
        value=${value#$'\n'}
        scopes+=("$scope")
        keys+=("$key")
        values+=("$value")
        alias["x${key#alias.}"]=1
    done < <(answer config --show-scope -z "$@")
    [[ $complete ]] || exit 1
    for i in "${!keys[@]}"; do
        value=${values[i]}
        if [[ ${scopes[i]} != system && ${scopes[i]} != global && ${scopes[i]} != command ]]; then
            [[ ${keys[i]} =~ ^alias\.[[:alnum:]-]+$ && $value =~ ^[[:alpha:]][[:alnum:]-]*$ ]] || continue
            # One that names another alias can go round in a circle.
            [[ -z ${alias["x$value"]-} ]] || continue
        fi
        printf '%s %s\n' "${keys[i]}" "$value"
    done
    exit 0
fi

export GIT_OPTIONAL_LOCKS=0 # status leaves the index alone
export GIT_NO_LAZY_FETCH=1  # a partial clone fetches nothing to answer
export GIT_TERMINAL_PROMPT=0
export GIT_PAGER=cat

override core.fsmonitor false
override core.hooksPath /dev/null
override hook.post-index-change.enabled false
override hook.reference-transaction.enabled false
override log.showSignature false
for key in gpg.program gpg.openpgp.program gpg.x509.program gpg.ssh.program gpg.ssh.defaultKeyCommand; do
    override "$key" "$FALSE"
done
override status.submoduleSummary false

# What a repository that was only cloned or set up by hand holds. Anything else in the folder's
# config, and its remotes are not asked: too many settings name a program for the connection.
plain='^(core\.(repositoryformatversion|filemode|bare|logallrefupdates|ignorecase|precomposeunicode|symlinks|autocrlf|safecrlf|eol|protecthfs|protectntfs|quotepath|untrackedcache|fsmonitor|hookspath)'
plain+='|extensions\.(objectformat|refstorage|worktreeconfig|relativeworktrees|partialclone)'
plain+='|remote\..*\.(url|pushurl|fetch|push|tagopt|prune|prunetags|mirror|promisor|partialclonefilter|gh-resolved|followremotehead|skipdefaultupdate|skipfetchall)'
plain+='|branch\..*\.(remote|pushremote|merge|rebase|description|vscode-merge-base|github-pr-owner-number)'
plain+='|submodule\..*\.(url|active|path|branch)|submodule\.active|remote\.pushdefault'
plain+='|user\.(name|email|signingkey)|pull\.(rebase|ff)|push\.(default|autosetupremote|followtags)|init\.defaultbranch|lfs\..*|color\..*'
plain+='|fetch\.prune|gc\.auto|maintenance\.(auto|strategy)|rerere\.enabled|merge\.conflictstyle|alias\..*)$'
own_settings=""

# The names of filters and hooks are free, so they come from the config. Listing it runs nothing.
declare -A filters=() hooks=()
complete=""
entries=0
while IFS= read -r -d '' scope && IFS= read -r -d '' entry; do
    if [[ $scope == end ]]; then
        complete=1
        continue
    fi
    ((++entries <= 20000)) || refuse "a config too big to go through"
    key=${entry%%$'\n'*}
    case $key in
        filter.*.*)
            name=${key#filter.}
            filters["x${name%.*}"]=1
            ;;
        hook.*.command | hook.*.event)
            name=${key#hook.}
            hooks["x${name%.*}"]=1
            ;;
    esac
    if [[ ($scope == local || $scope == worktree) && ! $key =~ $plain ]]; then
        own_settings=$key
    fi
done < <(answer config --list --show-scope -z)
[[ $complete ]] || exit 1 # a config that can't be read: run nothing

# Each name costs settings and time, and a folder decides how many there are.
((${#filters[@]} + ${#hooks[@]} <= 100)) || refuse "too many filters and hooks"
# No filter at all, the user's own included: git-lfs runs what the folder's config names.
for name in "${!filters[@]}"; do
    for part in clean smudge process; do
        override "filter.${name#x}.$part" ""
    done
    override "filter.${name#x}.required" false
done
for name in "${!hooks[@]}"; do
    override "hook.${name#x}.enabled" false
done

# Only a remote's branches need a connection.
if [[ $command == ls-remote && -z $own_settings ]]; then
    export GIT_ALLOW_PROTOCOL=${GIT_ALLOW_PROTOCOL-file:git:ssh:http:https}
else
    export GIT_ALLOW_PROTOCOL=none
fi

# What must hold after the caller's options: the last word counts. A look inside a submodule is
# a second git, under the submodule's own config, and there is nothing to add from one that only
# has uncommitted changes.
extra=()
case $command in
    status) extra=(--ignore-submodules=dirty) ;;
    diff) extra=(--ignore-submodules=dirty --no-ext-diff --no-textconv) ;;
    log | show) extra=(--no-ext-diff --no-textconv) ;;
esac
exec "$GIT" "${global[@]}" "$command" "${args[@]:0:end}" "${extra[@]}" "${args[@]:end}"
