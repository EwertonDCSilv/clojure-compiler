# Compiler container distribution discovery

- Status: **Discovery; all container behavior below is Planned.**
- Date: 2026-12-09.
- Docker Hub epic: [#610](https://github.com/EwertonDCSilv/clojure-compiler/issues/610).
- Related GHCR epic: [#95](https://github.com/EwertonDCSilv/clojure-compiler/issues/95).
  The maintainer explicitly chose to keep it separate and unchanged.
- Audited source: `f699f62de00cc205fbe92bf906cd591c5ff522fe`, fetched from
  `origin/master`; branch `docs/dockerhub-discovery` in a real Git worktree.

## Goal and boundary

Let users compile Clojure source with a public Docker Hub image without installing
Rust or the compiler on their host. The first proposed image contains the compiler
and the native toolchain needed by its `build` command. An application-runtime image
is a different artifact and is deferred.

This discovery changes documentation only. It does not introduce a Dockerfile,
workflow, image, credentials, compiler behavior or supported platform. No preparatory
tidy is justified: there is no compiler refactor needed to investigate packaging.
The documentation-only TDD exception applies; the structural baseline is
`make docs-check`. Implementation must use registered task issues, their Roadmap
estimates of at most 8, and `make agent-feature-guard ISSUE=<task>`.

## Verified starting point

| Finding | Source and consequence |
| --- | --- |
| There is no tracked Dockerfile or `.dockerignore`. | File inventory at the audited commit. Container build and publication remain unimplemented. |
| CI runs quality, coverage, benchmarks, conformance and runtime security checks. | [ci.yml](../.github/workflows/ci.yml). There is no registry publication job; preserve existing gates. |
| The product is `clojure-native`, package `clojure-native-cli`. | [CLI manifest](../src/compiler/clojure-native-cli/Cargo.toml) and [Makefile](../Makefile). `make release` builds the package; the container should additionally enforce `--locked`. |
| The CLI emits a host object and invokes `CC`, default `cc`, with `-O3`, linking libm (`-lm`, #996) when the program uses a `java.lang.Math` operation. | [main.rs](../src/compiler/clojure-native-cli/src/main.rs) and [runtime_cache.rs](../src/compiler/clojure-native-cli/src/runtime_cache.rs), native link step. The shipped compiler image needs the C compiler, headers and linker, not just the Rust binary. |
| The runtime, bootstrap core and compiler-owned namespaces are embedded. | [codegen runtime embedding](../src/compiler/clojure-codegen/src/lib.rs), [core](../src/compiler/clojure-native-cli/src/main.rs) and [builtin modules](../src/compiler/clojure-native-cli/src/project.rs). Normal builtins do not require a source checkout beside the installed CLI. |
| Dependency loading is offline and source-based. | [project.rs](../src/compiler/clojure-native-cli/src/project.rs). Mount project sources and explicit source/resource paths; do not promise Maven/JAR resolution. |
| Default native builds do not need a JDK. | [jvm_link.rs](../src/compiler/clojure-native-cli/src/jvm_link.rs). `--jvm-interop` needs `javac`, JNI headers and `-ldl`; resulting JVM-backed programs need a JVM and their Java dependencies. |
| Codegen uses `Triple::host()`. | [codegen](../src/compiler/clojure-codegen/src/lib.rs). Start with `linux/amd64`; QEMU or an image manifest alone does not prove ARM64 support. |
| The workspace declares Rust 1.74 but locked Cranelift 0.134.2 declares 1.94.0. | [workspace manifest](../Cargo.toml), [lockfile](../Cargo.lock), locally cached Cranelift manifest and [usage requirements](../docs/usage.md). The release build passed with Rust 1.97.1; do not select a Rust 1.74 builder from workspace metadata alone. |
| The workspace declares `MIT OR Apache-2.0`; tracked license files belong to external corpora. | `git ls-files '*LICENSE*' '*NOTICE*'`. Confirm the project's distributable license texts and dependency notices before publication; do not copy unrelated corpora into the image. |
| #95 is a GHCR roll-up with 34 Story points in the Roadmap. | GitHub issue and project item, inspected on 2026-12-09. It explicitly excludes Docker Hub. #610 is a separate roll-up, not permission to implement #95 directly. |

## Host probes executed

The worktree built its own release CLI with
`cargo build --release --locked -p clojure-native-cli`, using Rust/Cargo 1.97.1 on
Linux x86_64. The build succeeded. The installed Docker client and responding daemon
both report 29.2.1; no image was built, pulled or pushed during discovery.

The following probes ran in `target/container-discovery/` with a copied CLI and
input files, outside the source tree directories:

| Probe | Observed result |
| --- | --- |
| `./clojure-native --help` | Exit 0; CLI identifies itself as 0.0.1. |
| `./clojure-native build hello.clj -o hello`, with `examples/hello.clj` copied in | Exit 0. |
| `./hello` and `CLJN_GC_STRESS=1 ./hello` | Both print `Hello from native Clojure`. |
| Compile a file requiring `clojure.string`, then run normally and with GC stress | Both print `embedded,stdlib`, confirming embedded namespace resolution. |
| `CC=/missing-discovery-cc ./clojure-native build hello.clj -o missing-cc` | Nonzero exit and `falha ao invocar o linker`, confirming the external C-toolchain dependency. |
| `ldd ./clojure-native` | Host loader, `libc.so.6` and `libgcc_s.so.1`. |
| `ldd ./hello` | Host loader and `libc.so.6`. A standalone native executable is not necessarily statically linked. |

These are host probes, not container, non-root, offline-network or distribution
compatibility gates. Do not infer a minimum glibc version, base-image compatibility,
runtime package list, image size or cross-platform support from them.

## Planned image contract

Use one multi-stage image definition that both epics can consume. The builder pins
the Rust toolchain and base digest and runs a locked Cargo build from a clean
checkout. The delivered compiler stage contains the CLI, compatible shared libraries
and a C build toolchain. It need not contain Rust, Cargo caches, the complete source
tree, benchmarks or conformance corpora.

Evaluate a Debian/glibc base for the first slice; a digest, exact distribution and
package inventory remain undecided until container execution proves compatibility.
Do not copy this host's binary into an arbitrary older base. Pinning the base and
Cargo lock improves traceability but does not establish bit-for-bit reproducibility
or freeze package repositories. Define the OS package update/pinning policy too.
Docker documents [multi-stage builds](https://docs.docker.com/build/building/multi-stage/)
and [base/context practices](https://docs.docker.com/build/building/best-practices/).

Proposed interface: `ENTRYPOINT ["clojure-native"]`, working directory `/work`,
non-root execution and writable temporary storage. A bind-mounted project supplies
inputs and receives outputs. Acceptance must cover a caller's numeric UID/GID and
home-directory expectations, not only a fixed image user. Exclude `.git`, `target`,
`temp`, local configuration, credentials, PDFs and unrelated corpora from the context.

The first variant is native-only. Do not advertise `--jvm-interop` as ready without a
JDK-inclusive variant and its Java classpath/runtime tests. Keep it a documented
boundary rather than adding compiler special cases for Docker.

## Planned publication contract

Docker Hub owns the new epic; GHCR remains #95's destination. The repository name
is proposed as `docker.io/<confirmed-namespace>/clojure-compiler`. The GitHub username
does not establish Docker Hub namespace ownership, public access or write access.
Confirm those before provisioning publication.

PRs build and smoke-test without pushing or obtaining registry credentials.
A trusted protected workflow publishes the tested artifact, uses concurrency control
and verifies the pulled digest in a fresh job. Test before push and avoid an
unverified rebuild between testing and promotion; a second build is not evidence
that the same bytes were tested. If a candidate registry push is needed for
attestation checks, use an isolated candidate reference before release-tag promotion.
See Docker's [test-before-push flow](https://docs.docker.com/build/ci/github-actions/test-before-push/).

Docker Hub automation can use an appropriate personal or organization access token;
confirm the account model, scopes, expiry and rotation policy. Store the credential
in Actions secrets, not in the repository, Dockerfile, build arguments or layers.
GHCR publication uses a different credential model. See
[Docker access tokens](https://docs.docker.com/security/access-tokens/) and
[registry authentication examples](https://docs.docker.com/build/ci/github-actions/push-multi-registries/).

Proposed tags: full commit SHA for a traceable build, SemVer on published releases,
and `latest` only for stable releases. Tags are not intrinsically immutable: enforce
the release no-overwrite policy and record the digest for rollback. Decide whether
`master` publishes a development tag; it must never silently become `latest`.

The epic includes SBOM, provenance, signature verification and a vulnerability
policy. A local `load: true` test alone does not prove attestations were attached
to the pushed registry artifact. Verify them against the published digest and use
the precise signing subject supported by the selected implementation. Keep signing
identity and scanner failure-policy decisions explicit. Docker's
[attestation guide](https://docs.docker.com/build/ci/github-actions/attestations/)
also explains why build arguments must not carry secrets.

## Proposed delivery slices

All rows are **Planned**, not registered child issues or implementation approvals.
The initial roll-up estimate is 29 points; estimates must be refined when creating
tasks. Shared work should have one owning issue linked from both epics, rather than
two Dockerfiles or duplicate compiler changes. Neither registry epic must wait for
the other epic to finish before delivering its registry-specific workflow.

| Slice | Points | Dependencies | Executable acceptance |
| --- | ---: | --- | --- |
| Distribution contract | 3 | Maintainer decisions below | Specify namespace, base/ABI, license inventory, native/JVM boundary, user/mount behavior and tag policy. |
| Shared Dockerfile/context | 5 | Contract | Build from clean checkout with pinned inputs and locked Cargo; check image contents, labels, architecture and non-root default. |
| Shared container smoke gates | 5 | Dockerfile | Help; Hello World; builtin namespace; GC stress; writable output with caller UID/GID; no checkout or network; negative missing-toolchain case. |
| Docker Hub publication | 5 | Image and smoke gates | PR no-push path; protected login; publication of tested artifact; no conflicting release overwrite; pull/run by digest. |
| Supply-chain release gates | 8 | Publication candidate | SBOM, provenance, signature/identity checks, vulnerability policy and negative cases that block promotion. Split further if it exceeds 8 after refinement. |
| User and maintainer docs | 3 | Measured image/release contract | Verified English/Portuguese pull/build/CI examples, JVM limits, UID/GID, digest rollback, credential rotation and retention. |

Defer a minimal application-runtime image, ARM64, Windows containers, Kubernetes,
multi-registry promotion and Maven resolution. Reuse #95's shared tasks when they
are delivered; do not silently remove its broader acceptance criteria.

## Decisions required before implementation

1. Docker Hub namespace/account owner and repository visibility; access-token model.
2. Exact base, Rust pin, C packages and OS package pin/update policy; minimum
   supported loader/libc contract must come from container tests.
3. Release-only publishing versus an additional development tag on `master`;
   trusted trigger, protection and retention rules.
4. Image default user and the supported bind-mount/output ownership contract.
5. Project license texts and dependency notices to distribute.
6. Signing identity, vulnerability threshold, expiry/review rules for exceptions,
   and the release evidence to retain by digest.

No token value is needed in the discovery or issue body. Registry permissions and
the public repository have not been provisioned or verified. Those are publication
prerequisites, not blockers to finishing the shared image contract.
