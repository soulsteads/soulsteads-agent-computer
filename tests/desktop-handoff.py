#!/usr/bin/env python3
"""Qualify the desktop handoff against real applications in a rootless workspace."""
import base64
from io import BytesIO
import http.client
import json
from pathlib import Path
import re
import stat
import subprocess
import sys
import tempfile
import time

from PIL import Image

from browser_frame import READY, TYPED, assert_browser_frame


def main(binary, workspace):
    with tempfile.TemporaryDirectory(prefix="ac-desktop-") as temp:
        key_file = Path(temp) / "viewer.key"
        with subprocess.Popen(
            [binary, "mcp", workspace, "--allow-browser", "--allow-desktop",
             "--browser-web", str(key_file)],
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
            text=True,
        ) as child:
            try:
                exercise(child, key_file, workspace)
                child.stdin.close()
                assert child.wait(timeout=10) == 0, child.stderr.read()
            finally:
                if child.poll() is None:
                    child.kill()


def exercise(child, key_file, workspace):
    line = child.stderr.readline()
    listener = re.search(r"http://127\.0\.0\.1:(\d+)/", line)
    assert listener, line
    port = int(listener[1])
    origin = f"http://127.0.0.1:{port}"
    key = key_file.read_text().strip()
    assert re.fullmatch(r"[0-9a-f]{64}", key)
    assert stat.S_IMODE(key_file.stat().st_mode) == 0o600
    next_id = 0

    def rpc(method, params=None, *, notification=False):
        nonlocal next_id
        next_id += 1
        obj = {"jsonrpc": "2.0", "method": method}
        if not notification:
            obj["id"] = next_id
        if params is not None:
            obj["params"] = params
        child.stdin.write(json.dumps(obj) + "\n")
        child.stdin.flush()
        if notification:
            return None
        line = child.stdout.readline()
        assert line, child.stderr.read()
        reply = json.loads(line)
        assert reply["id"] == next_id and "result" in reply, reply
        return reply["result"]

    def tool(name, *, denied=False, **params):
        result = rpc("tools/call", {"name": name, "arguments": params})
        assert result.get("isError", False) == denied, (name, [
            part.get("text", part["type"]) for part in result.get("content", [])
        ])
        return result["content"][0]

    def api(op, surface="desktop", *, expected=200, header_overrides=None, **params):
        headers = {
            "Origin": origin,
            "Authorization": f"Bearer {key}",
            "Content-Type": "application/json",
        }
        headers.update(header_overrides or {})
        conn = http.client.HTTPConnection("127.0.0.1", port, timeout=15)
        try:
            conn.request("POST", "/api", json.dumps({"op": op, "surface": surface, **params}), headers)
            reply = conn.getresponse()
            data = reply.read()
            assert reply.status == expected, (op, surface, reply.status, data[:300])
            assert reply.getheader("Cache-Control") == "no-store"
            return json.loads(data)
        finally:
            conn.close()

    def png(frame):
        return base64.b64decode(frame["png"], validate=True)

    def desktop_image(frame):
        with Image.open(BytesIO(png(frame)), formats=["PNG"]) as image:
            assert image.size == (1024, 768)
            return image.convert("RGB")

    assert rpc("initialize", {
        "protocolVersion": "2025-11-25", "capabilities": {},
        "clientInfo": {"name": "real-desktop-handoff", "version": "1"},
    })["protocolVersion"] == "2025-11-25"
    rpc("notifications/initialized", notification=True)
    names = {t["name"] for t in rpc("tools/list")["tools"]}
    assert {"browser_open", "desktop_open", "desktop_screenshot"} <= names
    assert not ({"guest_run", "artifact_read", "job_status"} & names)

    tool("desktop_open")
    api("frame", expected=403, header_overrides={"Origin": "http://unexpected.invalid"})
    api("frame", expected=403, header_overrides={"Authorization": "Bearer " + "0" * 64})
    desktop_image(api("frame"))
    desktop_image({"png": tool("desktop_screenshot")["data"]})
    # Start a tiny trusted image fixture through the runner's owner shell,
    # never by granting shell or process launch to the viewer or the MCP client.
    display_script = r'''
        set -eu
        set -- /tmp/xvfb-run.*/Xauthority
        test "$#" -eq 1 && test -f "$1"
        auth=$1
        set -- /tmp/.X11-unix/X[0-9]*
        test "$#" -eq 1 && test -S "$1"
        exec /usr/bin/env -i PATH=/usr/bin:/bin HOME=/workspace LANG=C.UTF-8 \
            "DISPLAY=:${1##*/X}" "XAUTHORITY=$auth" /usr/bin/python3 /workspace/desktop-canary.py
    '''
    subprocess.run([
        "podman", "--remote=false", "exec", "-d", "--user=1000:1000",
        "--workdir=/workspace", f"soulsteads-ac-{workspace}",
        "/bin/sh", "-c", display_script,
    ], check=True, timeout=8, stdout=subprocess.DEVNULL)

    def wait_canary(color, *, present=True):
        for _ in range(15):
            image = desktop_image(api("frame"))
            color_at_target = image.getpixel((120, 120))
            if (color_at_target == color) == present:
                return
            time.sleep(0.15)
        raise AssertionError(f"desktop canary did not reach expected color, last: {color_at_target}")

    wait_canary(READY)
    api("click", expected=409, x=120, y=120)
    desktop_epoch = api("take")["epoch"]
    tool("desktop_click", denied=True, x=120, y=120)
    api("click", x=120, y=120, epoch=desktop_epoch)
    wait_canary(TYPED)
    api("return", epoch=desktop_epoch)
    api("click", expected=409, x=120, y=120, epoch=desktop_epoch)
    tool("desktop_click", x=120, y=120)
    wait_canary(TYPED, present=False)
    print("Real guest desktop takeover passed: owner click changed the window and agent click closed it after handback.", flush=True)

    tool("browser_open", profile="handoff", file="report.html")
    initial = api("frame", "browser")
    assert initial["tab"] == 1 and not initial["manual"]
    assert_browser_frame(png(initial), READY)
    for _ in range(8):
        with_browser = desktop_image(api("frame"))
        if any(count >= 256 and color == READY
               for count, color in with_browser.getcolors(1024 * 768)):
            break
        time.sleep(0.2)
    else:
        raise AssertionError("headed Chromium did not appear on the guest desktop")

    # Focus the browser input via the agent MCP path, then use desktop input
    # over the owner viewer. The browser tab's pixel marker proves same-state input.
    tool("browser_click", x=42, y=70)
    api("type", expected=409, text="blocked-before-take")
    epoch = api("take")["epoch"]
    assert api("frame")["manual"]
    assert api("frame", "browser")["manual"]
    tool("desktop_type", denied=True, text="agent-must-wait")
    tool("browser_type", denied=True, text="agent-must-wait")
    api("type", "browser", expected=409, epoch=epoch, tab=1, text="wrong-surface")
    api("type", text="report-verified", epoch=epoch)
    for _ in range(8):
        typed = api("frame", "browser")
        try:
            assert_browser_frame(png(typed), TYPED)
            break
        except AssertionError:
            time.sleep(0.2)
    else:
        raise AssertionError("desktop input did not update the same managed Chromium tab")
    after_desktop_typing = desktop_image(api("frame"))
    assert any(count >= 256 and color == TYPED
               for count, color in after_desktop_typing.getcolors(1024 * 768))
    api("return", "browser", expected=409, epoch=epoch)
    api("return", epoch=epoch)
    api("type", expected=409, text="blocked-after-return", epoch=epoch)
    assert not api("frame")["manual"]
    assert_browser_frame(base64.b64decode(tool("browser_screenshot")["data"]), TYPED)
    tool("desktop_press_key", key="Tab")
    tool("browser_close")
    print("Real guest desktop and browser handoff passed.")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit("usage: desktop-handoff.py <agent-computer binary> <workspace>")
    main(*sys.argv[1:])
