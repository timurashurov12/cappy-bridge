#!/bin/sh
# Установка Cappy Bridge одной командой (Mac, Linux; на Windows — в Git Bash):
#   curl -fsSL https://raw.githubusercontent.com/timurashurov12/cappy-bridge/main/install.sh | sh -s -- cursor
# Скачивает cappy последнего релиза под эту систему и подключает его к приложениям из аргументов
# (claude-desktop, cursor, windsurf, vscode, gemini, codex, all). Без аргументов — только скачивает
# и показывает, какие приложения есть.
set -e
repository="timurashurov12/cappy-bridge"

case "$(uname -s)" in
  MINGW*|MSYS*|CYGWIN*) extension=".exe" ;;
  *) extension="" ;;
esac
case "$(uname -s)-$(uname -m)" in
  Darwin-arm64) target="aarch64-apple-darwin" ;;
  Darwin-x86_64) target="x86_64-apple-darwin" ;;
  Linux-x86_64) target="x86_64-unknown-linux-musl" ;;
  Linux-aarch64|Linux-arm64) target="aarch64-unknown-linux-musl" ;;
  MINGW*-x86_64|MSYS*-x86_64|CYGWIN*-x86_64) target="x86_64-pc-windows-msvc" ;;
  *) echo "Cappy Bridge: нет готового файла для $(uname -s) $(uname -m)" >&2; exit 1 ;;
esac

download_directory=$(mktemp -d)
trap 'rm -rf "$download_directory"' EXIT
downloaded="$download_directory/cappy$extension"
echo "Скачиваю cappy для $target…" >&2
curl -fsSL "https://github.com/$repository/releases/latest/download/cappy-$target$extension" -o "$downloaded"
chmod +x "$downloaded"

# cappy install копирует себя в ~/.cappy-bridge/bin и вписывает этот путь в настройки приложений.
if [ "$#" -eq 0 ]; then
  mkdir -p "$HOME/.cappy-bridge/bin"
  cp "$downloaded" "$HOME/.cappy-bridge/bin/cappy$extension"
  "$HOME/.cappy-bridge/bin/cappy$extension" install
else
  "$downloaded" install "$@"
fi
echo "Готово. Ключ для плагина Figma: ~/.cappy-bridge/bin/cappy$extension key --copy" >&2
