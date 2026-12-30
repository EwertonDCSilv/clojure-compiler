#!/usr/bin/env bash
# Build configuration of the compilers a benchmark measures (#1474).
#
# Sourced by the benchmark runners, which write it next to their raw samples
# as `<raw>.metadata.txt` and summarize it in their reports. Each side of a run
# is a set of `<side>_<key>=<value>` lines, or `<key>=<value>` for a runner
# that measures one compiler and passes an empty side:
#   - the compiler path and its SHA-256;
#   - the lines of `<compiler> build --print-build-config <flags>`: the IR
#     pipeline, the IR mode, the experiment, the Cranelift level, the JVM
#     bridge, the JDK emulation and the arguments. A wrapper that injects flags
#     into `build`, such as `--ir-pipeline integral`, passes them on, so they
#     show up there;
#   - `<side>_build_config=unavailable` instead, for a compiler older than
#     the flag.
# The repository is `git_head` and `git_worktree`, `clean` or `dirty`.

# Prints the lines of side $1 (empty for no prefix): compiler $2 with the
# build flags "${@:3}".
build_config_lines() {
  local prefix="${1:+$1_}" compiler="$2" config
  shift 2
  printf '%scompiler=%s\n' "$prefix" "$compiler"
  printf '%scompiler_sha256=%s\n' "$prefix" "$(sha256sum -- "$compiler" | cut -d' ' -f1)"
  if config="$("$compiler" build --print-build-config "$@" 2>/dev/null)" && [[ -n "$config" ]]; then
    sed "s/^/$prefix/" <<<"$config"
  else
    printf '%sbuild_config=unavailable\n' "$prefix"
  fi
}

# Prints the one-line report summary of side $1, compiler $2 with the build
# flags "${@:3}": the path, the SHA-256 prefix and the configuration keys.
build_config_summary() {
  local prefix="${1:+$1_}" compiler="$2"
  build_config_lines "$@" | awk -v prefix="$prefix" -v path="$compiler" '
    { key = substr($0, length(prefix) + 1); split(key, kv, "=") }
    kv[1] == "compiler_sha256" { sha = substr(kv[2], 1, 16); next }
    kv[1] == "compiler" || kv[1] == "arguments" { next }
    { config = config (config == "" ? "" : ", ") key }
    END { printf "%s (sha256 %s; %s)\n", path, sha, config }'
}

# Prints `git_head` and `git_worktree` of repository $1.
git_state_lines() {
  printf 'git_head=%s\n' "$(git -C "$1" rev-parse HEAD 2>/dev/null || echo unavailable)"
  if [[ -n "$(git -C "$1" status --short 2>/dev/null)" ]]; then
    printf 'git_worktree=dirty\n'
  else
    printf 'git_worktree=clean\n'
  fi
}

# Prints the short HEAD of repository $1, with `-dirty` when its tree has
# changes.
git_revision_label() {
  local head
  head="$(git -C "$1" rev-parse --short HEAD 2>/dev/null || echo unavailable)"
  if [[ -n "$(git -C "$1" status --short 2>/dev/null)" ]]; then
    head="$head-dirty"
  fi
  printf '%s\n' "$head"
}
