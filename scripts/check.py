#!/usr/bin/env python3
"""Проверка моста через MCP — как его видит агент.

    python3 scripts/check.py                    # только список инструментов (без Figma)
    python3 scripts/check.py "Имя файла"         # плюс проверки в открытом файле Figma

С файлом нужен запущенный плагин Cappy Bridge. Проверки создают узлы с именем
«cappy-check» и сразу удаляют их; остальное в файле не трогается.
Бинарник: target/release/cappy (или путь в CAPPY).
"""
import json
import os
import subprocess
import sys
import time
import urllib.request

BINARY = os.environ.get("CAPPY", os.path.join(os.path.dirname(__file__), "..", "target", "release", "cappy"))
TOOLS = {"figma_status", "figma_call", "figma_execute", "figma_export", "figma_build", "figma_code",
         "figma_components", "figma_tokens", "figma_assets", "figma_compare"}


def bridge_answers(seconds):
    deadline = time.time() + seconds
    while time.time() < deadline:
        try:
            with urllib.request.urlopen("http://127.0.0.1:8788/ping", timeout=2) as response:
                return bool(json.load(response).get("ok"))
        except (OSError, ValueError):
            time.sleep(0.2)
    return False


class Mcp:
    def __init__(self):
        self.process = subprocess.Popen([BINARY, "mcp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                        stderr=subprocess.DEVNULL, text=True)
        self.next_id = 0
        self.request("initialize", {})
        self.send({"jsonrpc": "2.0", "method": "notifications/initialized"})

    def send(self, message):
        self.process.stdin.write(json.dumps(message) + "\n")
        self.process.stdin.flush()

    def request(self, method, params):
        self.next_id += 1
        self.send({"jsonrpc": "2.0", "id": self.next_id, "method": method, "params": params})
        while True:
            line = self.process.stdout.readline()
            if not line:
                raise RuntimeError("cappy mcp закрылся")
            message = json.loads(line)
            if message.get("id") == self.next_id:
                if "error" in message:
                    raise RuntimeError(message["error"])
                return message["result"]

    def tool(self, name, arguments):
        result = self.request("tools/call", {"name": name, "arguments": arguments})
        text = "".join(block.get("text", "") for block in result["content"] if block["type"] == "text")
        return bool(result.get("isError")), text

    def close(self):
        self.process.stdin.close()
        self.process.wait(timeout=10)


failures = []


def check(title, condition, detail=""):
    print(("  ok   " if condition else "  FAIL ") + title + ("" if condition else f"\n       {detail[:300]}"))
    if not condition:
        failures.append(title)


def json_of(text):
    try:
        return json.loads(text)
    except ValueError:
        return None


def main():
    session = sys.argv[1] if len(sys.argv) > 1 else None
    mcp = Mcp()

    print("Инструменты")
    tools = {tool["name"]: tool for tool in mcp.request("tools/list", {})["tools"]}
    check(f"ровно {len(TOOLS)} инструментов", set(tools) == TOOLS, f"есть: {sorted(tools)}")
    check("примеры в схеме figma_build",
          bool(tools.get("figma_build", {}).get("inputSchema", {}).get("properties", {}).get("tree", {}).get("examples")))
    check("примеры в схеме figma_execute",
          bool(tools.get("figma_execute", {}).get("inputSchema", {}).get("properties", {}).get("code", {}).get("examples")))

    check("мост запущен без вызова инструментов", bridge_answers(5))

    if not session:
        print("\nФайл не указан — проверки в Figma пропущены.")
        return finish(mcp)

    print(f"\nFigma: «{session}»")
    error, text = mcp.tool("figma_status", {})
    status = json_of(text) or {}
    check("мост жив и плагин подключён", not error and status.get("pluginAlive"), text)
    if failures:
        return finish(mcp)
    common = {"session": session}

    error, text = mcp.tool("figma_execute", {**common, "code": "return 1 + 1;"})
    check("figma_execute: результат", not error and text.strip() == "2", text)

    error, text = mcp.tool("figma_execute", {**common, "code":
        'const r = figma.createRectangle(); r.name = "cappy-check"; throw new Error("нарочно");'})
    check("figma_execute: ошибка возвращается", error and "нарочно" in text, text)
    error, text = mcp.tool("figma_execute", {**common, "code": 'return $.find("cappy-check").length;'})
    check("figma_execute: созданное при ошибке удалено", text.strip() == "0", text)

    error, text = mcp.tool("figma_execute", {**common, "code": "return figma.closePlugin;"})
    check("figma_execute: служебные методы закрыты", error and "closePlugin" in text, text)

    error, text = mcp.tool("figma_call", {**common, "op": "set", "args": {}})
    check("figma_call: set отклонён с подсказкой", error and "figma_execute" in text, text)

    error, text = mcp.tool("figma_call", {**common, "op": "selection"})
    check("figma_call: selection", not error and "count" in (json_of(text) or {}), text)

    error, text = mcp.tool("figma_build", {**common, "show": False, "tree":
        {"name": "cappy-check", "layout": "row", "padding": 8, "children": [{"text": "ok", "size": 12}]}})
    built = json_of(text) or {}
    check("figma_build: узел создан", not error and built.get("name") == "cappy-check", text)

    root = built.get("id")
    if root:
        error, text = mcp.tool("figma_call", {**common, "op": "tree", "args": {"target": f"id:{root}", "depth": 0, "brief": True}})
        tree = json_of(text) or {}
        check("figma_call tree brief: childCount, без размеров",
              tree.get("childCount") == 1 and "width" not in tree, text)
        error, text = mcp.tool("figma_call", {**common, "op": "find", "args": {"name": "^cappy-check$", "limit": 1}})
        found = json_of(text) or {}
        node = (found.get("nodes") or [{}])[0]
        check("figma_call find: коротко", set(node) <= {"id", "type", "name", "parent"} and node.get("id") == root, text)
        error, text = mcp.tool("figma_code", {**common, "target": f"id:{root}"})
        check("figma_code: эталон с data-figma-id", not error and f'data-figma-id="{root}"' in text, text)

    error, text = mcp.tool("figma_execute", {**common, "code":
        'const nodes = $.find("cappy-check"); nodes.forEach(n => n.remove()); return nodes.length;'})
    check("уборка: проверочные узлы удалены", not error, text)
    return finish(mcp)


def finish(mcp):
    mcp.close()
    print("\n" + ("Всё хорошо." if not failures else f"Не прошло: {len(failures)}"))
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
