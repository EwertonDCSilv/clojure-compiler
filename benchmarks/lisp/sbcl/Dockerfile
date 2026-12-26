# SBCL for the lisp-bench suite (#1158): Ubuntu 24.04 fixed by digest and the
# SBCL package fixed by version, so every run builds the same compiler.
FROM ubuntu@sha256:541f4bc68ba6724c7bbf055e3f8e9fd1be134f690a5521a22e7904249ed82f09
RUN apt-get update -qq \
 && DEBIAN_FRONTEND=noninteractive apt-get install -y -qq --no-install-recommends sbcl=2:2.2.9-1ubuntu2 \
 && rm -rf /var/lib/apt/lists/*
