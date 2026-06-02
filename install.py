#!/usr/bin/env python3
"""
claudelight installer
──────────────────────
1. Writes Claude Code hooks to ~/.claude/settings.json.
2. Optionally sets up autostart (LaunchAgent on macOS, ~/.profile on Linux).
3. Creates ~/.claude/hooks/notify-hook.sh as a thin shim so any existing hook
   references pointing to that path keep working.

Run once:      python3 install.py
Uninstall:     python3 install.py --uninstall
"""

import json
import os
import platform
import subprocess
import sys
import textwrap

SCRIPT_DIR    = os.path.dirname(os.path.abspath(__file__))
NOTIFY_SH     = os.path.join(SCRIPT_DIR, "scripts", "notify.sh")
NOTIFY_PY     = os.path.join(SCRIPT_DIR, "scripts", "notify.py")
BINARY        = os.path.join(SCRIPT_DIR, "target", "release", "claudelight")
SETTINGS_FILE = os.path.expanduser("~/.claude/settings.json")
HOOK_SH       = os.path.expanduser("~/.claude/hooks/notify-hook.sh")

# Hook event → client script argument
_HOOK_MAP = {
    "PreToolUse":   (".*", "running"),
    "Stop":         ("",   "stop"),
    "Notification": ("",   "notification"),
}


# ── settings.json helpers ─────────────────────────────────────────────────────

def _load():
    if not os.path.exists(SETTINGS_FILE):
        os.makedirs(os.path.dirname(SETTINGS_FILE), exist_ok=True)
        return {}
    with open(SETTINGS_FILE) as f:
        try:
            return json.load(f)
        except json.JSONDecodeError:
            return {}


def _save(data):
    with open(SETTINGS_FILE, "w") as f:
        json.dump(data, f, indent=2)
    print(f"  Updated {SETTINGS_FILE}")


def _cmd(arg):
    # Prefer shell script; fall back to Python if sh not available.
    if os.path.exists(NOTIFY_SH):
        return f'bash "{NOTIFY_SH}" {arg}'
    return f'{sys.executable} "{NOTIFY_PY}" {arg}'


def _entry_present(entries, cmd):
    for e in entries:
        if not isinstance(e, dict):
            continue
        for h in e.get("hooks", []):
            if isinstance(h, dict) and h.get("command") == cmd:
                return True
        if e.get("command") == cmd:
            return True
    return False


def install_hooks():
    data  = _load()
    hooks = data.setdefault("hooks", {})
    added = []

    for event, (matcher, arg) in _HOOK_MAP.items():
        cmd        = _cmd(arg)
        event_list = hooks.setdefault(event, [])
        if not _entry_present(event_list, cmd):
            event_list.append({
                "matcher": matcher,
                "hooks": [{"type": "command", "command": cmd}],
            })
            added.append(event)

    _save(data)
    if added:
        print(f"  Hooks added: {', '.join(added)}")
    else:
        print("  Hooks already present — nothing changed.")


def uninstall_hooks():
    data  = _load()
    hooks = data.get("hooks", {})
    removed = []

    for event, (_, arg) in _HOOK_MAP.items():
        cmd        = _cmd(arg)
        event_list = hooks.get(event, [])
        new_list   = []
        for e in event_list:
            skip = False
            if isinstance(e, dict):
                for h in e.get("hooks", []):
                    if isinstance(h, dict) and h.get("command") == cmd:
                        skip = True
                if e.get("command") == cmd:
                    skip = True
            if not skip:
                new_list.append(e)
        if len(new_list) < len(event_list):
            removed.append(event)
        hooks[event] = new_list

    _save(data)
    if removed:
        print(f"  Hooks removed: {', '.join(removed)}")
    else:
        print("  No matching hooks found.")


def create_hook_sh():
    """Shim so legacy notify-hook.sh references still work."""
    os.makedirs(os.path.dirname(HOOK_SH), exist_ok=True)
    content = textwrap.dedent(f"""\
        #!/usr/bin/env bash
        # claudelight shim — forwards Claude Code hooks to the notifier.
        exec bash "{NOTIFY_SH}" "${{1:-notification}}"
    """)
    with open(HOOK_SH, "w") as f:
        f.write(content)
    os.chmod(HOOK_SH, 0o755)
    print(f"  Created {HOOK_SH}")


# ── Autostart ─────────────────────────────────────────────────────────────────

def setup_autostart_macos():
    plist_dir  = os.path.expanduser("~/Library/LaunchAgents")
    plist_path = os.path.join(plist_dir, "com.claudelight.plist")
    log        = os.path.expanduser("~/.claude/claudelight.log")

    plist = textwrap.dedent(f"""\
        <?xml version="1.0" encoding="UTF-8"?>
        <!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN"
            "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
        <plist version="1.0">
        <dict>
            <key>Label</key><string>com.claudelight</string>
            <key>ProgramArguments</key>
            <array><string>{BINARY}</string></array>
            <key>RunAtLoad</key><true/>
            <key>KeepAlive</key><false/>
            <key>StandardOutPath</key><string>{log}</string>
            <key>StandardErrorPath</key><string>{log}</string>
        </dict>
        </plist>
    """)

    os.makedirs(plist_dir, exist_ok=True)
    with open(plist_path, "w") as f:
        f.write(plist)

    result = subprocess.run(["launchctl", "load", "-w", plist_path],
                            capture_output=True, text=True)
    if result.returncode == 0:
        print(f"  LaunchAgent loaded — claudelight starts at login.")
    else:
        print(f"  Plist written to {plist_path}")
        print(f"  Load manually:  launchctl load -w '{plist_path}'")


def setup_autostart_linux():
    profile = os.path.expanduser("~/.profile")
    marker  = "# claudelight autostart"
    snippet = textwrap.dedent(f"""
        {marker}
        if [ -z "$_CLAUDELIGHT_STARTED" ] && [ -x "{BINARY}" ]; then
            export _CLAUDELIGHT_STARTED=1
            "{BINARY}" >/dev/null 2>&1 &
        fi
    """).strip()

    existing = ""
    try:
        with open(profile) as f:
            existing = f.read()
    except FileNotFoundError:
        pass

    if marker in existing:
        print(f"  Autostart already in {profile}")
        return

    with open(profile, "a") as f:
        f.write("\n" + snippet + "\n")
    print(f"  Autostart appended to {profile}")


# ── Main ──────────────────────────────────────────────────────────────────────

def main():
    uninstall = "--uninstall" in sys.argv

    print("=" * 50)
    print(" claudelight installer")
    print("=" * 50)
    print()

    if uninstall:
        print("[1/1] Removing hooks …")
        uninstall_hooks()
        print("\nDone. Remove the LaunchAgent plist or ~/.profile entry manually")
        print("if you previously set up autostart.")
        return

    if not os.path.exists(BINARY):
        print(f"Binary not found at {BINARY}")
        print("Build first:  cargo build --release")
        print()

    print("[1/2] Installing Claude Code hooks …")
    install_hooks()
    create_hook_sh()

    print()
    print("[2/2] Autostart (optional) …")
    ans = input("  Start claudelight automatically at login? [y/N] ").strip().lower()
    if ans == "y":
        if platform.system() == "Darwin":
            setup_autostart_macos()
        else:
            setup_autostart_linux()
    else:
        print("  Skipped.")

    print()
    print("All done!")
    print()
    if os.path.exists(BINARY):
        print(f"Start now:  {BINARY} &")
    else:
        print(f"Build:      cargo build --release   (from {SCRIPT_DIR})")
        print(f"Then run:   {BINARY} &")


if __name__ == "__main__":
    main()
