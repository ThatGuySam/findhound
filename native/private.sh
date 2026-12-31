# Sourced by package.sh and cli.sh, from the repository's folder.
# Programs hold build paths. Keep this computer's user name and folders out.
here=$(pwd -P)
export RECALL_CHECKOUT=/build/src
export RUSTFLAGS="--remap-path-prefix=$HOME=/build --remap-path-prefix=$here=/build/src"
export CFLAGS="-ffile-prefix-map=$HOME=/build -ffile-prefix-map=$here=/build/src"
export CXXFLAGS=$CFLAGS

# Stop if any file below a folder still holds one. GitHub's machines have none.
check_private() {
  [[ -z ${GITHUB_ACTIONS:-} ]] || return 0
  # Temporary folders are written with and without /private. The shorter one matches both.
  if grep -rlaF -e "$HOME/" -e "${here#/private}" "$1"; then
    echo "These files hold a path from this computer." >&2
    exit 1
  fi
}
