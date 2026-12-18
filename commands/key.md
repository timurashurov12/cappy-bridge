---
description: Скопировать ключ моста в буфер обмена — вставить в плагин Figma
allowed-tools: Bash(pbcopy:*), Bash(xclip:*), Bash(test:*)
---
Скопируй ключ моста в буфер обмена, не показывая его: на macOS `pbcopy < ~/.cappy-bridge/token`, на Linux
`xclip -selection clipboard < ~/.cappy-bridge/token`. Ключ не печатать и не читать в ответ.
Если файла нет (`test -f ~/.cappy-bridge/token`), он появится при первом обращении к Figma — вызови `figma_status`, потом скопируй.
Скажи: «Ключ в буфере обмена. Вставьте его в окно плагина Cappy Bridge и нажмите „Подключить“. Это нужно один раз.»
