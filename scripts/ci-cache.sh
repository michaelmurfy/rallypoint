# Sourced by the plan jobs of ci.yml and engines.yml (`. scripts/ci-cache.sh`). Needs gh, GH_TOKEN with actions:read.

# tree_hash PATH...: one hash of the git objects at HEAD (no file is read, so it is instant even for engine/).
tree_hash() {
  h=$(for p; do git rev-parse "HEAD:$p" || exit 1; done) || return 1
  printf '%s\n' "$h" | git hash-object --stdin
}

# job_hash JOB FILE: one hash of a job's text in a workflow, without its comments.
job_hash() {
  t=$(awk -v job="$1:" '/^  [a-z0-9_-]+:/ { on = $1 == job } on && !/^ *#/' "$2")
  [ -n "$t" ] || { echo "no job $1 in $2" >&2; return 1; }
  printf '%s\n' "$t" | git hash-object --stdin
}

# cached KEY: a cache with exactly this key exists where this run could restore it: main or this run's own ref.
# Not any ref: a pull request from a fork can save any key under its own ref, and that must not skip work elsewhere.
# An API error answers no, so the work runs (never skipped by accident).
cached() {
  for ref in refs/heads/main ${GITHUB_REF:+"$GITHUB_REF"}; do
    gh api -X GET "repos/$GITHUB_REPOSITORY/actions/caches" -f key="$1" -f ref="$ref" \
      --jq ".actions_caches[] | select(.key == \"$1\") | .id" 2>/dev/null | grep -q . && return 0
  done
  return 1
}

# pending NAME HASH VALUE...: the matrix of VALUEs whose marker passed-NAME-VALUE-HASH is missing, as step outputs
# NAME=["a","b"] and NAME_hash=HASH. A job saves its marker after passing (.github/actions/mark-passed).
pending() {
  name=$1 hash=$2 list=
  shift 2
  for v; do cached "passed-$name-$v-$hash" || list="$list,\"$v\""; done
  echo "$name=[${list#,}]"
  echo "${name}_hash=$hash"
}
