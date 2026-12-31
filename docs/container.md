# Compiler container image

Tracking: [#612](https://github.com/EwertonDCSilv/clojure-compiler/issues/612), the
first image/publication slice of GHCR epic
[#95](https://github.com/EwertonDCSilv/clojure-compiler/issues/95).
The separate Docker Hub epic is
[#610](https://github.com/EwertonDCSilv/clojure-compiler/issues/610).

## Local build and contract

The Dockerfile builds `clojure-native` with locked Cargo dependencies and Rust
1.97.1 on a digest-pinned Debian Bookworm builder. Its final stage contains the CLI,
GCC/C headers/linker and compatible shared libraries. Runtime, bootstrap core and
built-in Clojure namespaces are embedded. Rust/Cargo and the source checkout are
not required inside the delivered compiler image.

Linux amd64 is the tested target. The image is a compiler environment; generated
programs may dynamically depend on glibc. This does not establish compatibility
with an arbitrary host, a static executable or another architecture. The native-only
image does not supply the JDK/JNI/JVM required by `--jvm-interop`.

From the repository root, with Docker and a running daemon:

```bash
make container-build
make container-test
make test-container-publish
```

`CONTAINER_IMAGE` selects the local image tag. Smoke tests require Bash, Python for
the publication-policy tests, and the Linux `id`/`stat` commands. They run the image
with `--network none`, compile a mounted source using an embedded namespace, run it
normally and with GC stress, check output UID/GID and reject a missing C compiler.

The image defaults to UID/GID 10001 and `/work`. To compile a writable local project
with output owned by the caller, use the caller's UID/GID:

```bash
docker run --rm --network none --user "$(id -u):$(id -g)" \
  --mount "type=bind,source=$PWD,target=/work" \
  clojure-compiler:local build examples/hello.clj -o hello
docker run --rm --network none --user "$(id -u):$(id -g)" \
  --mount "type=bind,source=$PWD,target=/work" --entrypoint /work/hello \
  clojure-compiler:local
```

The compiler image includes a writable `/tmp`. A caller-selected UID need not have
an account/home in the image; programs that expect one must provide it explicitly.
Project dependencies and resources must be mounted and passed through the existing
CLI paths; the image does not add a Maven resolver.

Only manifests, `src/`, `config/runtime-inventory.tsv` (embedded by
`clojure-codegen`) and the patched `vendor/cranelift-codegen` (the
`[patch.crates-io]` source) enter the build context. Base digests and Cargo.lock are
fixed, while Debian packages resolve from the distribution repositories at build
time for security updates. This is a traceable build, not a bit-for-bit reproducible
build claim. A rebuild with changed packages can have a different image ID.

## GHCR publication

The image is `ghcr.io/ewertondcsilv/clojure-compiler`. The
[first successful master publication](https://github.com/EwertonDCSilv/clojure-compiler/actions/runs/48571263624)
verified commit `02a05afed85250f4e153ef649e22ec95c3294bab` and published `edge`
with digest `sha256:e00937e6ebedac20dec738411f2dde54d2d812ff757a028bb5d2682704c05952`.
New runs must still pass the build and publication checks; an existing tag does
not prove that a newer revision has been published.

[The image workflow](../.github/workflows/container.yml) builds/tests PRs without
registry write permissions, saves the tested image as a one-day Actions artifact,
and gives `packages: write` only to the master/tag publishing job. That job
loads the artifact, checks source/revision labels, logs in with `GITHUB_TOKEN` in
a temporary Docker configuration, and publishes that same image without rebuilding.
The repository gates (`make pre-push`) run in this workflow only before a
publication; on a pull request, CI already runs them.
GitHub documents [GHCR authentication and repository association](https://docs.github.com/en/packages/working-with-a-github-packages-registry/working-with-the-container-registry).

The build job and existing CI jobs share
[runner preparation](../.github/actions/prepare-runner/action.yml): system tools,
GCC 14 as `cc`/`gcc` (the size budget of #1277 is measured with it) and locked
Cargo dependencies are installed before offline documentation checks.
A fresh runner does not inherit a developer's tools or populated Cargo cache.
All five general CI jobs use the same Rust 1.97.1 toolchain as the image job and
Docker builder, avoiding floating-toolchain lint and instrumentation differences.

Master builds publish `sha-<full-commit>` and then advance `edge` after pull and
smoke verification. A pushed Git tag also builds/tests an image and publishes it
under the same name: `v1.2.3` becomes
`ghcr.io/ewertondcsilv/clojure-compiler:v1.2.3`. Tag runs do not advance `edge` or
create a competing SHA reference. A stable release tag, `vMAJOR.MINOR.PATCH`,
then advances `latest` after the same pull and smoke verification, when it is the
highest stable release among the repository tags; a pre-release such as
`v1.2.3-rc.1`, any other tag name, and an older release published later leave
`latest` unchanged. Master never moves `latest`. Tag deletion skips image
generation.

Tag publication requires a commit reachable from `origin/master`, checked with
the complete history before registry authentication. Protect release tags in
repository rulesets and restrict their creation/update to authorized maintainers.
Docker-compatible tag names contain 1–128 ASCII letters, digits, underscores,
dots or hyphens and start with a letter, digit or underscore. `edge`, `latest`
and the `sha-` prefix are reserved. Tags containing `/` or `+` still generate the
build artifact, but publication fails with a name-validation diagnostic.

The publisher rejects a SHA or Git-tag image reference that already points to a
different image, verifies the pulled image ID and reruns container smoke tests.
A rebuild with changed packages must use a new revision/tag. Network/authentication
failures are not treated as missing tags. This publishes exact Git tag names and
compares versions only to decide whether `latest` moves; it does not interpret
SemVer ranges.

For example, after the workflow has been merged and the tagged commit is in master:

```bash
git tag v1.2.3
git push origin v1.2.3
# After that tag's image workflow succeeds:
docker pull ghcr.io/ewertondcsilv/clojure-compiler:v1.2.3
docker pull ghcr.io/ewertondcsilv/clojure-compiler:latest  # newest stable release
```

This slice exports a single-platform image without BuildKit provenance so that
the registry manifest's config digest can be compared with the tested image ID.
Attested image-index promotion requires its own verification contract in the
supply-chain follow-up.

The workflow summary records the verified digest. Once publication succeeds:

```bash
docker pull ghcr.io/ewertondcsilv/clojure-compiler:edge
docker run --rm ghcr.io/ewertondcsilv/clojure-compiler:edge --help
# For a pinned build or rollback, use the digest recorded by a successful run:
docker pull ghcr.io/ewertondcsilv/clojure-compiler@sha256:<recorded-digest>
```

A repository/package administrator must confirm package access and visibility.
GHCR packages are initially private by default; making the repository public does
not by itself prove anonymous package pulls work. See
[package visibility](https://docs.github.com/en/packages/learn-github-packages/configuring-a-packages-access-control-and-visibility).

SemVer range aliases (such as `1.2`), SBOM/provenance attestations, signing, vulnerability policy,
retention and distribution-license inventories remain follow-ups under #95. This
first workflow does not claim that the full epic is complete.
