#!/usr/bin/env bash
# Exercise the installed compiler image offline, including mounted output ownership.
set -euo pipefail

image="${1:-clojure-compiler:local}"
architecture="$(docker image inspect "$image" --format '{{.Os}}/{{.Architecture}}')"
[[ "$architecture" == linux/amd64 ]]
revision="$(docker image inspect "$image" --format '{{ index .Config.Labels "org.opencontainers.image.revision" }}')"
[[ "$revision" =~ ^[0-9a-f]{40}$ ]]
source="$(docker image inspect "$image" --format '{{ index .Config.Labels "org.opencontainers.image.source" }}')"
[[ "$source" == https://github.com/EwertonDCSilv/clojure-compiler ]]
default_uid="$(docker run --rm --pull=never --network none --entrypoint id "$image" -u)"
[[ "$default_uid" != 0 ]]
docker run --rm --pull=never --network none "$image" --help > /dev/null
docker run --rm --pull=never --network none --entrypoint sh "$image" -ec \
    'command -v cc; ! command -v cargo; ! command -v rustc'

scratch="$(mktemp -d)"
trap 'rm -rf -- "$scratch"' EXIT
cat > "$scratch/main.clj" <<'CLJ'
(ns container.smoke (:require [clojure.string :as str]))
(println "Hello from native Clojure")
(println (str/join "," ["embedded" "stdlib"]))
CLJ

container=(docker run --rm --pull=never --network none
    --user "$(id -u):$(id -g)"
    --mount "type=bind,source=$scratch,target=/work" --workdir /work)
"${container[@]}" "$image" build main.clj -o hello
[[ "$(stat -c %u "$scratch/hello")" == "$(id -u)" ]]
[[ "$(stat -c %g "$scratch/hello")" == "$(id -g)" ]]
expected=$'Hello from native Clojure\nembedded,stdlib'
actual="$("${container[@]}" --entrypoint /work/hello "$image")"
[[ "$actual" == "$expected" ]]
actual="$("${container[@]}" --env CLJN_GC_STRESS=1 --entrypoint /work/hello "$image")"
[[ "$actual" == "$expected" ]]

if "${container[@]}" --env CC=/missing-container-cc "$image" build main.clj -o missing \
    > "$scratch/missing.stdout" 2> "$scratch/missing.stderr"; then
    echo 'Falha: build deveria rejeitar o compilador C ausente.' >&2
    exit 1
fi
grep -Fq 'falha ao invocar o linker' "$scratch/missing.stderr"
echo 'OK: imagem amd64, usuário não-root, build offline, stdlib, GC e permissões.'
