FROM rust:1.97.1-bookworm@sha256:0e2bcaef56d041a486784e54104a81aebe0da44bd03019bd70bc0401e42e4a97 AS builder
WORKDIR /build
COPY Cargo.toml Cargo.lock ./
COPY src/ src/
COPY config/runtime-inventory.tsv config/
COPY vendor/cranelift-codegen/ vendor/cranelift-codegen/
RUN cargo build --release --locked -p clojure-native-cli

FROM debian:bookworm-slim@sha256:e67eeead736ff7bbe258ef088bff683635c561b1fcfefad0806c1df4ab49ce0e
RUN apt-get update \
    && apt-get install -y --no-install-recommends build-essential ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --gid 10001 compiler \
    && useradd --uid 10001 --gid compiler --create-home compiler \
    && mkdir /work && chown compiler:compiler /work
COPY --from=builder /build/target/release/clojure-native /usr/local/bin/clojure-native
COPY Cargo.toml Cargo.lock /usr/share/doc/clojure-native/
ARG VCS_REF=unknown
LABEL org.opencontainers.image.title="clojure-native compiler" \
    org.opencontainers.image.source="https://github.com/EwertonDCSilv/clojure-compiler" \
    org.opencontainers.image.revision="$VCS_REF" \
    org.opencontainers.image.version="$VCS_REF" \
    org.opencontainers.image.licenses="MIT OR Apache-2.0"
USER 10001:10001
WORKDIR /work
ENTRYPOINT ["clojure-native"]
CMD ["--help"]
