# Установка Cappy Bridge на Windows одной командой (PowerShell):
#   & ([scriptblock]::Create((irm https://raw.githubusercontent.com/timurashurov12/cappy-bridge/main/install.ps1))) claude-code
# Скачивает cappy.exe последнего релиза и подключает его к приложениям из аргументов
# (claude-code, claude-desktop, cursor, windsurf, vscode, gemini, codex, all).
$ErrorActionPreference = "Stop"
$repository = "timurashurov12/cappy-bridge"
if ($env:PROCESSOR_ARCHITECTURE -ne "AMD64") {
    Write-Error "Cappy Bridge: нет готового файла для $($env:PROCESSOR_ARCHITECTURE)"
}
$directory = Join-Path $HOME ".cappy-bridge\bin"
New-Item -ItemType Directory -Force -Path $directory | Out-Null
$binary = Join-Path $directory "cappy.exe"
Write-Host "Скачиваю cappy для x86_64-pc-windows-msvc…"
Invoke-WebRequest -UseBasicParsing "https://github.com/$repository/releases/latest/download/cappy-x86_64-pc-windows-msvc.exe" -OutFile "$binary.part"
Move-Item -Force "$binary.part" $binary
& $binary install @args
Write-Host "Готово. Ключ для плагина Figma: $binary key --copy"
