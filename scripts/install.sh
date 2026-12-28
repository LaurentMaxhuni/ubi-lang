#!/bin/sh
# Installs the Ubi CLI: curl -fsSL <url>/install.sh | sh
# UBI_VERSION picks a release tag. UBI_INSTALL_DIR picks the folder.
# UBI_NO_MENU=1 skips the menu. UBI_NO_MODIFY_PATH=1 leaves PATH unticked in it.
# UBI_WITH=android,rust,vscode adds extras without the menu.
set -eu

fail() { echo "ubi install: $1" >&2; exit 1; }

# Whether someone can use the menu. A piped script's own stdin is the pipe.
can_ask() {
  [ -z "${CI:-}" ] && [ -z "${UBI_NO_MENU:-}" ] && [ -t 1 ] && (: </dev/tty) 2>/dev/null
}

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

  if [ -n "${UBI_WITH:-}" ] || can_ask; then
    # Releases up to 0.3.0 have no setup command.
    if "$tmp/ubi" setup --probe </dev/null >/dev/null 2>&1; then
      set -- setup
      [ -z "${UBI_INSTALL_DIR:-}" ] || set -- "$@" --dir "$dir"
      [ -z "${UBI_NO_MODIFY_PATH:-}" ] || set -- "$@" --no-path
      code=0
      if [ -n "${UBI_WITH:-}" ]; then
        "$tmp/ubi" "$@" --yes --with "$UBI_WITH" </dev/null || code=$?
      else
        "$tmp/ubi" "$@" </dev/tty || code=$?
      fi
      [ "$code" -ne 130 ] || echo "Nothing was installed."
      exit "$code"
    fi
    [ -z "${UBI_WITH:-}" ] || echo "Ubi $tag cannot add extras. Installing Ubi only."
  fi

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
