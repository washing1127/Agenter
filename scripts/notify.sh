#!/usr/bin/env bash
# claudelight client — send a status update from any shell context.
#
# Usage:
#   notify.sh running
#   notify.sh '{"source":"hermes","status":"error","msg":"oops"}'
#   notify.sh stop              ← reads Claude Code Stop-hook JSON from stdin
#
# Works from: local terminals, SSH sessions, WSL2, cron, etc.
# The only dependency is nc (netcat) or /dev/tcp fallback.

PORT=62957
HOST=127.0.0.1

_send() {
    local msg="$1"
    # Try nc; macOS BSD nc closes after stdin EOF (no -q needed), Linux GNU nc needs -q0
    if command -v nc &>/dev/null; then
        if printf '%s\n' "$msg" | nc -q 0 "$HOST" "$PORT" 2>/dev/null; then
            return 0
        fi
        if printf '%s\n' "$msg" | nc "$HOST" "$PORT" 2>/dev/null; then
            return 0
        fi
    fi
    # Bash /dev/tcp fallback (no nc needed)
    if (printf '%s\n' "$msg" > /dev/tcp/"$HOST"/"$PORT") 2>/dev/null; then
        return 0
    fi
    return 1   # claudelight not running — fail silently
}

if [[ $# -lt 1 ]]; then
    echo "Usage: notify.sh <status|json>" >&2
    exit 1
fi

STATUS="$1"

if [[ "$STATUS" == "stop" ]]; then
    # Claude Code Stop hook: read JSON from stdin, decide success vs error.
    PAYLOAD="$(cat)"
    if echo "$PAYLOAD" | grep -qiE '"is_error"\s*:\s*true|"error"\s*:'; then
        _send '{"status":"error"}'
    else
        _send '{"status":"success"}'
    fi
elif [[ "$STATUS" == "notification" ]]; then
    # Drain stdin so the hook process doesn't block, then notify.
    cat > /dev/null
    _send '{"status":"waiting"}'
else
    # Pass through verbatim (plain string or JSON object).
    _send "$STATUS"
fi
