#!/usr/bin/env python3
"""
claudelight client — Python edition.
Same as notify.sh but used when the caller already has Python available.

Usage:
  python3 notify.py running
  python3 notify.py stop          # reads Claude Code Stop-hook JSON from stdin
  python3 notify.py notification  # reads stdin, sends "waiting"
  python3 notify.py '{"source":"hermes","status":"error"}'
"""
import json
import socket
import sys

HOST = "127.0.0.1"
PORT = 62957


def send(msg: str) -> bool:
    try:
        s = socket.create_connection((HOST, PORT), timeout=1.0)
        s.sendall((msg.rstrip("\n") + "\n").encode())
        s.close()
        return True
    except OSError:
        return False


def main() -> None:
    if len(sys.argv) < 2:
        sys.exit(0)

    arg = sys.argv[1].strip()

    if arg == "stop":
        raw = ""
        try:
            raw = sys.stdin.read(4096)
        except Exception:
            pass
        try:
            payload = json.loads(raw)
            status = "error" if (payload.get("is_error") or payload.get("error")) else "success"
        except Exception:
            status = "success"
        send(json.dumps({"status": status}))

    elif arg == "notification":
        try:
            sys.stdin.read()
        except Exception:
            pass
        send('{"status":"waiting"}')

    else:
        # Pass through: either a plain word ("running") or a JSON object.
        send(arg)

    # Exit 0 regardless — hook failure should not block Claude Code.


if __name__ == "__main__":
    main()
