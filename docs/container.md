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

Only manifests and `src/` enter the build context. Base digests and Cargo.lock are
fixed, while Debian packages resolve from the distribution repositories at build
time for security updates. This is a traceable build, not a bit-for-bit reproducible
build claim. A rebuild with changed packages can have a different image ID.

## GHCR publication

**Planned until the implementation PR is merged and its master workflow succeeds:**
the image is `ghcr.io/ewertondcsilv/clojure-compiler`. Do not assume a package or tag
exists solely because this guide or the workflow is present on a feature branch.

[The image workflow](../.github/workflows/container.yml) builds/tests PRs without
registry write permissions, saves the tested image as a one-day Actions artifact,
and gives `packages: write` only to the trusted master publishing job. That job
loads the artifact, checks source/revision labels, logs in with `GITHUB_TOKEN` in
a temporary Docker configuration, and publishes that same image without rebuilding.
GitHub documents [GHCR authentication and repository association](https://docs.github.com/en/packages/working-with-a-github-packages-registry/working-with-the-container-registry).

The build job and existing CI jobs share
[runner preparation](../.github/actions/prepare-runner/action.yml): system tools
and locked Cargo dependencies are installed before offline documentation checks.
A fresh runner does not inherit a developer's tools or populated Cargo cache.

The first tags are `sha-<full-commit>` and `edge`. The publisher rejects a SHA tag
that points to a different image, verifies the pulled image ID, reruns container
smoke tests and only then advances `edge`. A same-SHA rebuild with changed packages
is intentionally rejected; update the source/pins and publish a new revision.
Network/authentication failures are not treated as missing tags.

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

Stable SemVer/`latest`, SBOM/provenance attestations, signing, vulnerability policy,
retention and distribution-license inventories remain follow-ups under #95. This
first workflow does not claim that the full epic is complete.
