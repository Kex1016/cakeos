# git for the programs that look into a folder by themselves: Tab completion and the prompt. git
# obeys the folder it runs in: an unpacked archive could start programs through its config,
# hooks, filters, remotes or aliases. Looking is not running, so nothing of the folder's runs
# from here. Never put it in front of the shell's own git.
# GIT and FALSE are set by the Nix file that wraps it.

# git's own options, up to the command: they say which repository is meant.
global=()
while (($#)); do
    case $1 in
        -C | -c | --git-dir | --work-tree | --namespace | --config-env | --attr-source)
            global+=("$1")
            shift
            if (($#)); then
                global+=("$1")
                shift
            fi
            ;;
        -*)
            global+=("$1")
            shift
            ;;
        *) break ;;
    esac
done
command=""
if (($#)); then
    command=$1
    shift
fi

# Settings from the environment win over every config file, submodules' included.
count=${GIT_CONFIG_COUNT:-0}
override() {
    export "GIT_CONFIG_KEY_$count=$1" "GIT_CONFIG_VALUE_$count=$2"
    count=$((count + 1))
    export GIT_CONFIG_COUNT=$count
}

# The folder's aliases go to carapace only when they stay inside git: it takes the first word of
# a "!" alias for the name of a completer, and some of those run a program or a file by that
# name. The user's own aliases are all passed on.
if [[ $command == config && " $* " == *" --get-regexp "*alias* ]]; then
    declare -A alias=()
    scopes=() keys=() values=()
    while IFS= read -r -d '' scope && IFS= read -r -d '' entry; do
        key=${entry%%$'\n'*}
        value=${entry#"$key"}
        value=${value#$'\n'}
        scopes+=("$scope")
        keys+=("$key")
        values+=("$value")
        alias[${key#alias.}]=1
    done < <("$GIT" "${global[@]}" config --show-scope -z "$@")
    wait $!
    for i in "${!keys[@]}"; do
        value=${values[i]}
        if [[ ${scopes[i]} == local || ${scopes[i]} == worktree ]]; then
            [[ ${keys[i]} != *[[:space:]]* && $value != *[$'\n\r']* ]] || continue
            # A first word that is an option or another alias can lead anywhere, or in a circle.
            read -r first _ <<<"$value" || true
            [[ $first == [[:alpha:]]* && -z ${alias[$first]-} ]] || continue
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
plain+='|fetch\.prune|gc\.auto|maintenance\.(auto|strategy)|rerere\.enabled|merge\.conflictstyle)$'
own_settings=""

# The names of filters and hooks are free, so they come from the config. Listing it runs nothing.
while IFS= read -r -d '' scope && IFS= read -r -d '' entry; do
    key=${entry%%$'\n'*}
    case $key in
        # No filter at all, the user's own included: git-lfs runs what the folder's config names.
        filter.*.*)
            name=${key#filter.}
            name=${name%.*}
            for part in clean smudge process; do
                override "filter.$name.$part" ""
            done
            override "filter.$name.required" false
            ;;
        hook.*.command | hook.*.event)
            name=${key#hook.}
            override "hook.${name%.*}.enabled" false
            ;;
    esac
    if [[ ($scope == local || $scope == worktree) && ! $key =~ $plain ]]; then
        own_settings=$key
    fi
done < <("$GIT" "${global[@]}" config --list --show-scope -z)
wait $! # a config that can't be read: run nothing

# Only a remote's branches need a connection.
if [[ $command == ls-remote && -z $own_settings ]]; then
    export GIT_ALLOW_PROTOCOL=${GIT_ALLOW_PROTOCOL-file:git:ssh:http:https}
else
    export GIT_ALLOW_PROTOCOL=none
fi

case $command in
    "") exec "$GIT" "${global[@]}" ;;
    # A look inside a submodule is a second git, under the submodule's own config. There is
    # nothing to add from one that only has uncommitted changes.
    status | diff)
        # The last word on submodules counts, so ours goes after the caller's options.
        args=()
        while (($#)) && [[ $1 != -- ]]; do
            args+=("$1")
            shift
        done
        exec "$GIT" "${global[@]}" "$command" "${args[@]}" --ignore-submodules=dirty "$@"
        ;;
    *) exec "$GIT" "${global[@]}" "$command" "$@" ;;
esac
