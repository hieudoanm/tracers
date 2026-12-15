#!/usr/bin/env python3
"""Capture screenshots of the tracers CLI and graph explorer.

Writes PNGs to assets/screenshots/. Invoked by assets/screenshots.sh, which
builds the debug binary and locates a Python with playwright installed.
The CLI shots run against a fresh scan of the tracers repository itself.

Requires: `pip install playwright` and `playwright install chromium`.
Override the binary with TRACERS_BIN=/path/to/tracers.
"""

import html
import os
import subprocess
import sys
import tempfile
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
TRACERS = Path(os.environ.get("TRACERS_BIN", REPO / "target" / "debug" / "tracers"))
OUT_DIR = REPO / "assets" / "screenshots"

VIEWPORT = {"width": 1600, "height": 900}
DEVICE_SCALE = 2


def run_tracers(args, cwd):
    return subprocess.run(
        [str(TRACERS), *args],
        cwd=cwd,
        capture_output=True,
        text=True,
    )


TERM_CSS = """
  * { box-sizing: border-box; }
  body {
    margin: 0;
    min-height: 100vh;
    background: #0d1117;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 32px;
    font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif;
  }
  .term {
    width: 980px;
    background: #0b1020;
    border: 1px solid #1e293b;
    border-radius: 12px;
    overflow: hidden;
    box-shadow: 0 24px 60px rgba(0,0,0,.5);
  }
  .bar {
    display: flex; align-items: center; gap: 8px;
    padding: 10px 14px; background: #0f172a;
    border-bottom: 1px solid #1e293b;
  }
  .dot { width: 12px; height: 12px; border-radius: 50%; }
  .r { background: #ff5f57; } .y { background: #febc2e; } .g { background: #28c840; }
  .title { margin-left: 10px; color: #64748b; font: 12px ui-monospace, Menlo, monospace; }
  pre {
    margin: 0; padding: 18px 20px 22px;
    color: #cbd5e1;
    font: 13px/1.65 ui-monospace, SFMono-Regular, Menlo, monospace;
    white-space: pre-wrap; word-break: break-word;
  }
  .cmd { color: #a78bfa; }
  .dim { color: #64748b; }
"""


def term_page(command, output):
    safe_out = html.escape(output.rstrip("\n"))
    safe_cmd = html.escape(command)
    return f"""<!doctype html><html><head><meta charset="utf-8"><style>{TERM_CSS}</style></head>
<body><div class="term">
  <div class="bar"><span class="dot r"></span><span class="dot y"></span><span class="dot g"></span>
    <span class="title">zsh — tracers</span></div>
  <pre><span class="cmd">$</span> {safe_cmd}
<span class="dim">#</span> {safe_out}</pre>
</div></body></html>"""


def capture_cli(page, name, args, cwd, max_lines=80):
    proc = run_tracers(args, cwd)
    output = proc.stdout + proc.stderr
    lines = output.rstrip("\n").split("\n")
    if len(lines) > max_lines:
        output = "\n".join(lines[:max_lines]) + f"\n… ({len(lines) - max_lines} more lines)"
    command = "tracers " + " ".join(args)
    page.set_viewport_size({"width": 1200, "height": 800})
    page.set_content(term_page(command, output))
    page.locator(".term").screenshot(path=str(OUT_DIR / f"{name}.png"))
    print(f"  {name}.png")


def capture_viewer(page, graph_html):
    page.set_viewport_size(VIEWPORT)
    page.goto(graph_html.as_uri())
    page.wait_for_function(
        "document.getElementById('statNodes') && "
        "document.getElementById('statNodes').textContent !== '—'",
        timeout=60000,
    )
    page.wait_for_timeout(10000)  # let the force simulation settle on ~8k nodes
    page.click("#btnFit")
    page.wait_for_timeout(1200)

    def shot(name):
        page.screenshot(path=str(OUT_DIR / f"{name}.png"))
        print(f"  {name}.png")

    shot("viewer-overview")

    # Community colouring + legend
    page.click("#togCommunityRow")
    page.wait_for_timeout(600)
    shot("viewer-communities")

    # Isolate the largest community via its legend entry
    items = page.query_selector_all("#communityLegend .comm-item")
    if len(items) > 1:
        items[1].click()
        page.wait_for_timeout(600)
        shot("viewer-community-focus")
        items[0].click()  # back to "All communities"
        page.wait_for_timeout(400)

    # Search highlighting
    page.click("#togCommunityRow")  # colours back to node kinds
    page.wait_for_timeout(300)
    page.fill("#search", "Graph")
    page.wait_for_timeout(500)
    shot("viewer-search")
    page.fill("#search", "")
    page.wait_for_timeout(300)

    # Node selection: click a grid of points until the info card appears
    selected = False
    for y in range(120, 840, 90):
        for x in range(560, 1540, 110):
            page.mouse.click(x, y)
            page.wait_for_timeout(120)
            if page.evaluate(
                "document.getElementById('infoCard').classList.contains('visible')"
            ):
                selected = True
                break
        if selected:
            break
    if selected:
        page.wait_for_timeout(300)
        shot("viewer-node")
    else:
        print("  viewer-node.png skipped (no node hit)")


def main():
    try:
        from playwright.sync_api import sync_playwright
    except ImportError:
        sys.exit(
            "playwright not installed for this Python.\n"
            "  pip install playwright && playwright install chromium"
        )

    if not TRACERS.exists():
        sys.exit(f"tracers binary not found at {TRACERS} — run `cargo build -p tracers-cli` first")

    OUT_DIR.mkdir(parents=True, exist_ok=True)

    with tempfile.TemporaryDirectory(prefix="tracers-shots-") as tmp:
        tmp = Path(tmp)

        # Scan the tracers repository itself — a real ~8k-node graph.
        proc = run_tracers(
            ["scan", str(REPO), "-o", str(tmp / "graph"), "--no-tracers-dir", "--no-cache"],
            cwd=REPO,
        )
        if proc.returncode != 0:
            sys.exit(f"scan failed:\n{proc.stderr}")
        graph_json = tmp / "graph.json"
        graph_html = tmp / "graph.html"

        with sync_playwright() as p:
            browser = p.chromium.launch()
            page = browser.new_page(viewport=VIEWPORT, device_scale_factor=DEVICE_SCALE)

            print("CLI screenshots:")
            cli_jobs = [
                ("cli-scan", ["scan", ".", "--no-tracers-dir", "--no-cache"], REPO, 40),
                ("cli-stats", ["stats", "--graph", str(graph_json)], REPO, 80),
                ("cli-communities", ["communities", "--graph", str(graph_json), "--limit", "12"], REPO, 80),
                ("cli-hubs", ["hubs", "--graph", str(graph_json), "--limit", "10"], REPO, 80),
                ("cli-hotspots", ["hotspots", "--graph", str(graph_json), "--limit", "8"], REPO, 80),
                ("cli-explain", ["explain", "struct:crates/tracers-analysis/src/graph/graph_types.rs::GraphBuilder", "--graph", str(graph_json)], REPO, 80),
                ("cli-callers", ["callers", "function:crates/tracers-core/src/query/convenience.rs::resolve_unique", "--graph", str(graph_json)], REPO, 80),
                ("cli-terse", ["callers", "function:crates/tracers-core/src/query/convenience.rs::resolve_unique", "--graph", str(graph_json), "--terse"], REPO, 80),
                ("cli-report", ["report", "--graph", str(graph_json)], REPO, 70),
                ("cli-diagnose", ["diagnose", "--graph", str(graph_json), "--limit", "40"], REPO, 80),
                ("cli-bench", ["bench", "--graph", str(graph_json), "--limit", "50"], REPO, 80),
            ]
            for name, args, cwd, max_lines in cli_jobs:
                capture_cli(page, name, args, cwd, max_lines)

            print("Viewer screenshots:")
            capture_viewer(page, graph_html)

            # Static export formats: callflow map and containment tree.
            # The tree starts collapsed, so filter it to a subtree for the shot.
            for fmt in ("callflow", "tree"):
                proc = run_tracers(
                    ["graph", "--graph", str(graph_json), "--format", fmt, "-o", str(tmp / f"{fmt}.html")],
                    cwd=REPO,
                )
                if proc.returncode == 0 and (tmp / f"{fmt}.html").exists():
                    page.set_viewport_size(VIEWPORT)
                    page.goto((tmp / f"{fmt}.html").as_uri())
                    page.wait_for_timeout(3000)
                    if fmt == "tree":
                        page.fill("#search", "graph_builder")
                        page.wait_for_timeout(1200)
                    page.screenshot(path=str(OUT_DIR / f"viewer-{fmt}.png"))
                    print(f"  viewer-{fmt}.png")
                else:
                    print(f"  viewer-{fmt}.png skipped ({proc.stderr.strip()[:120]})")

            browser.close()

    print(f"Done — screenshots in {OUT_DIR}")


if __name__ == "__main__":
    main()
