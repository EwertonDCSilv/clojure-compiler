#!/usr/bin/env bash
set -euo pipefail

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
repository="$(cd -- "$script_dir/.." && pwd)"
command="${1:-verify}"

cd "$repository"

case "$command" in
  verify | parity-baseline)
    CARGO_NET_OFFLINE=true cargo build --release --locked \
      -p clojure-native-cli \
      -p clojure-test-support
    ;;
  list | oracle | reader-coverage | help | -h | --help)
    cargo build --release --locked -p clojure-test-support
    ;;
  *)
    echo "unknown conformance command: $command" >&2
    echo "use: verify, list, reader-coverage, parity-baseline, oracle --check, or oracle --bless" >&2
    exit 2
    ;;
esac

# The bootstrap interpreter has no lazy sequences (#1198), so a case it runs
# can grow without bound: the baseline limits every process it starts to a
# 4 GiB address space. The limit is set after the build, which needs more.
if [ "$command" = parity-baseline ]; then
  ulimit -v 4194304
fi

exec "$repository/target/release/clojure-conformance" "$@"
