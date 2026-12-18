#!/bin/sh
# Запуск моста для Claude Code. Порядок: готовый bin/cappy → собранный target/release/cappy →
# скачать файл своей версии из GitHub Releases → собрать через cargo.
plugin_root=$(cd "$(dirname "$0")/.." && pwd)
repository="timurashurov12/cappy-bridge"

case "$(uname -s)" in
  MINGW*|MSYS*|CYGWIN*) extension=".exe" ;;
  *) extension="" ;;
esac
installed="$plugin_root/bin/cappy$extension"

for binary in "$installed" "$plugin_root/target/release/cappy$extension"; do
  [ -x "$binary" ] && exec "$binary" "$@"
done

target=""
case "$(uname -s)-$(uname -m)" in
  Darwin-arm64) target="aarch64-apple-darwin" ;;
  Darwin-x86_64) target="x86_64-apple-darwin" ;;
  Linux-x86_64) target="x86_64-unknown-linux-musl" ;;
  Linux-aarch64|Linux-arm64) target="aarch64-unknown-linux-musl" ;;
  MINGW*-x86_64|MSYS*-x86_64|CYGWIN*-x86_64) target="x86_64-pc-windows-msvc" ;;
esac

version=$(sed -n 's/.*"version": *"\([^"]*\)".*/\1/p' "$plugin_root/.claude-plugin/plugin.json" | head -1)
if [ -n "$target" ] && [ -n "$version" ] && command -v curl >/dev/null 2>&1; then
  url="https://github.com/$repository/releases/download/v$version/cappy-$target$extension"
  echo "[cappy-bridge] скачиваю cappy $version для $target…" >&2
  if curl -fsSL "$url" -o "$installed.part"; then
    chmod +x "$installed.part" && mv "$installed.part" "$installed" && exec "$installed" "$@"
  fi
  rm -f "$installed.part"
  echo "[cappy-bridge] не скачался: $url" >&2
fi

if command -v cargo >/dev/null 2>&1; then
  echo "[cappy-bridge] собираю cappy из исходников…" >&2
  cargo build --release --quiet --manifest-path "$plugin_root/Cargo.toml" >&2 \
    && exec "$plugin_root/target/release/cappy$extension" "$@"
fi
echo "[cappy-bridge] нет файла cappy для этой системы: скачайте его из https://github.com/$repository/releases или установите Rust (https://rustup.rs)" >&2
exit 1
