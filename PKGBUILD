pkgname=kde-otp-hook
pkgver=0.1.0
pkgrel=1
pkgdesc="KDE Connect SMS OTP hook"
arch=('x86_64')
depends=('dbus' 'kdeconnect')
makedepends=('rust' 'cargo' 'pkgconf')
source=("kde-otp-hook@.service" "kde-otp-hook.env")
sha256sums=(
  '0e72f3d840c6d2106ee0b43938c580ef067746160b0a18a939b924c052537cf8'
  '5285cf14887921434919ef2e84550f7eec43dd36160f7e11b13b334118dc0c46'
)
_tmpbuilddir=""
if [[ -z "${BUILDDIR:-}" ]]; then
  _tmpbuilddir="$(mktemp -d -t "${pkgname}-build.XXXXXX")"
  BUILDDIR="$_tmpbuilddir"
  trap '[[ -n "${_tmpbuilddir:-}" ]] && rm -rf "$_tmpbuilddir"' EXIT
fi

prepare() {
  local src="$srcdir/$pkgname"
  if [[ "$srcdir" == "$startdir"* ]]; then
    return 0
  fi
  cp -a "$startdir" "$src"
  rm -rf "$src/target"
}

build() {
  local src="$srcdir/$pkgname"
  if [[ ! -d "$src" ]]; then
    src="$startdir"
  fi
  cd "$src"
  CARGO_TARGET_DIR="$srcdir/target" cargo build --release --locked
}

package() {
  local src="$srcdir/$pkgname"
  if [[ ! -d "$src" ]]; then
    src="$startdir"
  fi
  local filesrc="$src"
  if [[ ! -f "$filesrc/kde-otp-hook@.service" ]]; then
    filesrc="$startdir"
  fi
  install -Dm755 "$srcdir/target/release/kde-otp-hook" \
    "$pkgdir/usr/bin/kde-otp-hook"
  install -Dm644 "$filesrc/kde-otp-hook@.service" \
    "$pkgdir/usr/lib/systemd/user/kde-otp-hook@.service"
  install -Dm644 "$filesrc/kde-otp-hook.env" \
    "$pkgdir/usr/share/kde-otp-hook/kde-otp-hook.env"
}
