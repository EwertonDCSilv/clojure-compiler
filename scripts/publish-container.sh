#!/usr/bin/env bash
# Publish the tested image only from trusted master runs; never replace a SHA tag.
set -euo pipefail

if [[ "${GITHUB_REPOSITORY:-}" != EwertonDCSilv/clojure-compiler \
    || "${GITHUB_REF:-}" != refs/heads/master \
    || ! "${GITHUB_EVENT_NAME:-}" =~ ^(push|workflow_dispatch)$ ]]; then
    echo 'Publicação permitida apenas em push/dispatch de master no repositório oficial.' >&2
    exit 2
fi
if [[ ! "${GITHUB_SHA:-}" =~ ^[0-9a-f]{40}$ ]]; then
    echo 'GITHUB_SHA inválido.' >&2
    exit 2
fi

image="${1:-clojure-compiler:ci}"
registry="ghcr.io/${GITHUB_REPOSITORY,,}"
reference="$registry:sha-$GITHUB_SHA"
revision="$(docker image inspect "$image" --format '{{ index .Config.Labels "org.opencontainers.image.revision" }}')"
[[ "$revision" == "$GITHUB_SHA" ]]
source="$(docker image inspect "$image" --format '{{ index .Config.Labels "org.opencontainers.image.source" }}')"
[[ "$source" == "https://github.com/$GITHUB_REPOSITORY" ]]
tested_id="$(docker image inspect "$image" --format '{{.Id}}')"

: "${GHCR_TOKEN:?Defina GHCR_TOKEN para autenticar a publicação.}"
: "${GITHUB_ACTOR:?Defina GITHUB_ACTOR para autenticar a publicação.}"
auth_dir="$(mktemp -d)"
trap 'rm -rf -- "$auth_dir"' EXIT
printf '%s' "$GHCR_TOKEN" | docker --config "$auth_dir" login ghcr.io \
    --username "$GITHUB_ACTOR" --password-stdin

if docker --config "$auth_dir" manifest inspect "$reference" \
    > "$auth_dir/manifest.json" 2> "$auth_dir/manifest.error"; then
    existing_id="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1])).get("config", {}).get("digest", ""))' "$auth_dir/manifest.json")"
    if [[ "$existing_id" != "$tested_id" ]]; then
        echo "A tag SHA já aponta para outra imagem: $reference" >&2
        exit 1
    fi
elif grep -Eiq 'manifest unknown|no such manifest|manifest_unknown|name_unknown' "$auth_dir/manifest.error"; then
    docker tag "$image" "$reference"
    docker --config "$auth_dir" push "$reference"
else
    cat "$auth_dir/manifest.error" >&2
    exit 1
fi

docker --config "$auth_dir" pull "$reference"
[[ "$(docker image inspect "$reference" --format '{{.Id}}')" == "$tested_id" ]]
scripts/test-container.sh "$reference"
digest="$(docker image inspect "$reference" --format '{{json .RepoDigests}}' \
    | python3 -c 'import json,sys; prefix=sys.argv[1]+"@"; print(next(x for x in json.load(sys.stdin) if x.startswith(prefix)))' "$registry")"
docker tag "$reference" "$registry:edge"
docker --config "$auth_dir" push "$registry:edge"
printf 'Imagem publicada e verificada: %s\n' "$digest"
if [[ -n "${GITHUB_STEP_SUMMARY:-}" ]]; then
    printf 'Imagem verificada: `%s`\n' "$digest" >> "$GITHUB_STEP_SUMMARY"
fi
