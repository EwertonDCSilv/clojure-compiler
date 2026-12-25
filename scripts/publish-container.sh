#!/usr/bin/env bash
# Publish tested master/tag images without replacing immutable image references.
# Master advances `edge`; the newest stable release tag (vMAJOR.MINOR.PATCH)
# advances `latest`. Both move only after the pulled image passes the smoke test.
set -euo pipefail

stable_release_pattern='^v[0-9]+\.[0-9]+\.[0-9]+$'

# Print the highest stable release among the repository tags and tag "$1".
newest_stable_release() {
    { git tag --list; printf '%s\n' "$1"; } | grep -E "$stable_release_pattern" | sort -V | tail -n 1
}

if [[ "${GITHUB_REPOSITORY:-}" != EwertonDCSilv/clojure-compiler \
    || ! "${GITHUB_EVENT_NAME:-}" =~ ^(push|workflow_dispatch)$ ]]; then
    echo 'Publicação permitida apenas em push/dispatch do repositório oficial.' >&2
    exit 2
fi
if [[ ! "${GITHUB_SHA:-}" =~ ^[0-9a-f]{40}$ ]]; then
    echo 'GITHUB_SHA inválido.' >&2
    exit 2
fi

git_tag=""
case "${GITHUB_REF:-}" in
    refs/heads/master) ;;
    refs/tags/*)
        git_tag="${GITHUB_REF#refs/tags/}"
        if [[ "$GITHUB_EVENT_NAME" != push \
            || ! "$git_tag" =~ ^[A-Za-z0-9_][A-Za-z0-9_.-]{0,127}$ \
            || "$git_tag" == edge || "$git_tag" == latest || "$git_tag" == sha-* ]]; then
            echo "Tag Git inválida ou reservada para publicação Docker: $git_tag" >&2
            exit 2
        fi
        if ! git merge-base --is-ancestor "$GITHUB_SHA" refs/remotes/origin/master; then
            echo 'A tag deve apontar para um commit do histórico de master.' >&2
            exit 2
        fi
        ;;
    *)
        echo 'Publicação permitida apenas em master ou tags de seu histórico.' >&2
        exit 2
        ;;
esac

image="${1:-clojure-compiler:ci}"
registry="ghcr.io/${GITHUB_REPOSITORY,,}"
reference="$registry:sha-$GITHUB_SHA"
if [[ -n "$git_tag" ]]; then
    reference="$registry:$git_tag"
fi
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
        echo "A tag já aponta para outra imagem: $reference" >&2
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
moving_tag=""
if [[ -z "$git_tag" ]]; then
    moving_tag=edge
elif [[ "$git_tag" =~ $stable_release_pattern \
    && "$(newest_stable_release "$git_tag")" == "$git_tag" ]]; then
    moving_tag=latest
fi
if [[ -n "$moving_tag" ]]; then
    docker tag "$reference" "$registry:$moving_tag"
    docker --config "$auth_dir" push "$registry:$moving_tag"
fi
printf 'Imagem publicada e verificada: %s\n' "$digest"
if [[ -n "${GITHUB_STEP_SUMMARY:-}" ]]; then
    printf 'Imagem verificada: `%s`\n' "$digest" >> "$GITHUB_STEP_SUMMARY"
fi
