#!/bin/sh
# Installs the Ubi CLI: curl -fsSL <url>/install.sh | sh
# UBI_VERSION picks a release tag. UBI_INSTALL_DIR picks the folder.
set -eu

fail() { echo "ubi install: $1" >&2; exit 1; }

# Everything runs from main so a truncated download cannot run half a script.
main() {
  repo=https://github.com/LaurentMaxhuni/ubi-lang
  dir=${UBI_INSTALL_DIR:-$HOME/.local/bin}

  case "$(uname -s)-$(uname -m)" in
    Linux-x86_64) target=linux-x64 ;;
    Darwin-arm64) target=macos-arm64 ;;
    Darwin-x86_64) target=macos-x64 ;;
    *) fail "no prebuilt release for $(uname -s) $(uname -m). Build from source: $repo#install" ;;
  esac

  tag=${UBI_VERSION:-}
  if [ -z "$tag" ]; then
    # Previews are prereleases, which GitHub's releases/latest link skips.
    feed=$(curl -fsSL "$repo/releases.atom") || fail "could not list releases"
    tag=$(printf '%s\n' "$feed" | sed -n 's|.*<link rel="alternate".*/releases/tag/\(v[0-9][^"]*\)".*|\1|p' | head -n 1)
    [ -n "$tag" ] || fail "no release found at $repo/releases"
  fi

  name=ubi-$tag-$target.tar.gz
  tmp=$(mktemp -d)
  trap 'rm -rf "$tmp"' EXIT
  echo "Downloading $name"
  curl -fsSL -o "$tmp/$name" "$repo/releases/download/$tag/$name" || fail "download failed"
  curl -fsSL -o "$tmp/$name.sha256" "$repo/releases/download/$tag/$name.sha256" || fail "checksum download failed"
  if command -v sha256sum >/dev/null 2>&1; then
    (cd "$tmp" && sha256sum -c "$name.sha256" >/dev/null) || fail "checksum mismatch"
  else
    (cd "$tmp" && shasum -a 256 -c "$name.sha256" >/dev/null) || fail "checksum mismatch"
  fi

  tar -xzf "$tmp/$name" -C "$tmp"
  version=$("$tmp/ubi" --version) || fail "this build does not run on your system"
  mkdir -p "$dir"
  # Copy then rename, so a running ubi is replaced safely.
  cp "$tmp/ubi" "$dir/.ubi-new"
  mv -f "$dir/.ubi-new" "$dir/ubi"
  echo "Installed $version to $dir/ubi"

  case ":$PATH:" in
    *":$dir:"*) ;;
    *) printf 'Add it to your PATH by putting this line in your shell profile:\n  export PATH="%s:$PATH"\n' "$dir" ;;
  esac
}

main
