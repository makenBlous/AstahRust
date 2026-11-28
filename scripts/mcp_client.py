#!/usr/bin/env python3
"""
AstahRust V2 真实 MCP stdio 客户端驱动器。

用法示例:
  python scripts/mcp_client.py --tool create_project --args '{"path":"examples/demo.json","name":"Demo"}'
  python scripts/mcp_client.py --tool apply_batch --args-file /tmp/batch.json
  python scripts/mcp_client.py --list-tools
"""

import argparse
import json
import os
import subprocess
import sys


def default_exe_path() -> str:
    root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    exe = "astahrust.exe" if os.name == "nt" else "astahrust"
    return os.path.join(root, "target", "debug", exe)


def main() -> int:
    parser = argparse.ArgumentParser(description="Invoke AstahRust real MCP server over stdio JSON-RPC 2.0")
    parser.add_argument("--exe", default=default_exe_path(), help="Path to astahrust binary")
    parser.add_argument("--list-tools", action="store_true", help="Call tools/list and print specs")
    parser.add_argument("--tool", help="MCP tool name to call")
    parser.add_argument("--args", default=None, help="JSON string of tool arguments")
    parser.add_argument("--args-file", default=None, help="Path to JSON file of tool arguments")
    args = parser.parse_args()

    if not args.list_tools and not args.tool:
        parser.error("Must specify either --list-tools or --tool <name>")

    if not os.path.exists(args.exe):
        print(f"ERROR: astahrust binary not found at {args.exe}", file=sys.stderr)
        return 2

    tool_args = {}
    if args.args_file:
        with open(args.args_file, "r", encoding="utf-8") as f:
            tool_args = json.load(f)
    elif args.args:
        tool_args = json.loads(args.args)

    lines = [
        json.dumps(
            {
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": {"protocolVersion": "2024-11-05"},
            },
            ensure_ascii=False,
        ),
        json.dumps(
            {
                "jsonrpc": "2.0",
                "method": "notifications/initialized",
            },
            ensure_ascii=False,
        ),
    ]

    if args.list_tools:
        lines.append(json.dumps({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}, ensure_ascii=False))
    else:
        lines.append(
            json.dumps(
                {
                    "jsonrpc": "2.0",
                    "id": 2,
                    "method": "tools/call",
                    "params": {"name": args.tool, "arguments": tool_args},
                },
                ensure_ascii=False,
            )
        )

    payload = "\n".join(lines) + "\n"
    proc = subprocess.run(
        [args.exe, "mcp"],
        input=payload.encode("utf-8"),
        capture_output=True,
    )
    if proc.returncode != 0:
        sys.stderr.write(proc.stderr.decode("utf-8", errors="replace"))
        return proc.returncode

    stdout_text = proc.stdout.decode("utf-8", errors="replace")
    responses = [json.loads(line) for line in stdout_text.splitlines() if line.strip()]
    if len(responses) < 2:
        print(f"ERROR: unexpected MCP response count: {responses}", file=sys.stderr)
        return 1

    resp = responses[-1]
    if "error" in resp:
        print(json.dumps(resp, ensure_ascii=False, indent=2), file=sys.stderr)
        return 1

    result = resp.get("result", {})
    if not args.list_tools and result.get("isError"):
        content = result.get("content", [])
        msg = content[0].get("text", "") if content else json.dumps(result, ensure_ascii=False)
        print(f"MCP TOOL ERROR: {msg}", file=sys.stderr)
        return 1

    if "structuredContent" in result:
        print(json.dumps(result["structuredContent"], ensure_ascii=False, indent=2))
    else:
        print(json.dumps(result, ensure_ascii=False, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
