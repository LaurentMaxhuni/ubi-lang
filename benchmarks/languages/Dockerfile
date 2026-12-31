# Every compiler in the comparison, pinned and checked against a SHA-256.
FROM ubuntu:24.04
RUN apt-get update && apt-get install -y --no-install-recommends \
      build-essential ca-certificates clang curl libssl-dev lld python3 time xz-utils zstd \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /opt

RUN fetch() { curl -fsSL --retry 3 -o "$2" "$1" && echo "$3  $2" | sha256sum -c -; } \
    && fetch https://static.rust-lang.org/rustup/dist/x86_64-unknown-linux-gnu/rustup-init rustup-init \
         dd881cd289f588cae10e098b675fe77e2dc66cba7246a2ef2381f33a0f363c13 \
    && fetch https://go.dev/dl/go1.27.5.linux-amd64.tar.gz go.tar.gz \
         174b28eaedab04ef98bf14ee72d24122d14f66fcde618c76028b61d9f88fff91 \
    && fetch https://nodejs.org/dist/v22.23.4/node-v22.23.4-linux-x64.tar.xz node.tar.xz \
         1805bcd35e6815559bd2eb97db438d3fdb0eb3a5e6a977b7c1badca76337e9ce \
    && fetch https://github.com/anomalyco/blood/releases/download/v0.0.28/blood-0.0.28-linux-x86_64.tar.gz blood.tar.gz \
         6722f48ec0407017595c0539682077132385607710f1657e3766884a6483365b \
    && fetch https://github.com/mikamika06/rattleup/releases/download/rattle-3237c1496/rattle-x86_64-linux.tar.zst rattle.tar.zst \
         71fce15c5c67b74e81a5236d9e5d1a3018adb6ad7244cd82bafa6cd810b3d78f \
    && fetch https://github.com/LaurentMaxhuni/ubi-lang/releases/download/v0.5.0/ubi-v0.5.0-linux-x64.tar.gz ubi.tar.gz \
         cb1ab32e690c4a74f63c61e515905a3b2e8cea15ecd30c4e20e8b2ae14bf9032 \
    && chmod +x rustup-init \
    && CARGO_HOME=/opt/cargo RUSTUP_HOME=/opt/rustup ./rustup-init -y --profile minimal --default-toolchain 1.97.1 --no-modify-path \
    && tar -xf go.tar.gz \
    && mkdir node blood ubi \
    && tar -xf node.tar.xz -C node --strip-components=1 \
    && tar -xf blood.tar.gz -C blood \
    && tar -xf ubi.tar.gz -C ubi \
    && zstd -dc rattle.tar.zst | tar -xf - \
    # Unofficial build. Independent bootstraps report this hash in anthropics/rattle#13.
    && echo "f33002fbf311d44a0c1d4df229dbcbed5bdb06e401a992fb12f615fdc35747e0  rattle-x86_64-linux/bin/rattle" | sha256sum -c - \
    && rm -f rustup-init *.tar.*

ENV CARGO_HOME=/opt/cargo RUSTUP_HOME=/opt/rustup RATTLE_HOME=/opt/rattle-x86_64-linux \
    PATH=/opt/cargo/bin:/opt/go/bin:/opt/node/bin:/opt/blood:/opt/rattle-x86_64-linux/bin:/opt/ubi:/usr/local/bin:/usr/bin:/bin
WORKDIR /work
