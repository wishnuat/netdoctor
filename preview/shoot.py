"""Screenshots of the real UI with a mocked backend (fictional data).

    npx vite --config preview/vite.preview.config.ts      # other terminal
    python preview/shoot.py
"""
import os
from pathlib import Path

from playwright.sync_api import sync_playwright

OUT = Path(__file__).resolve().parent / "out"


def main():
    OUT.mkdir(exist_ok=True)
    with sync_playwright() as p:
        b = p.chromium.launch(channel="chrome", headless=True)
        for scheme in ("light", "dark"):
            for sc in ("good", "wifi", "isp"):
                page = b.new_page(viewport={"width": 1060, "height": 740}, color_scheme=scheme, device_scale_factor=1.5)
                page.goto(f"http://localhost:1487/?scenario={sc}", wait_until="domcontentloaded", timeout=120000)
                page.wait_for_selector(".node", timeout=120000)
                page.wait_for_timeout(9000 if sc == "good" else 3000)  # let sparklines fill
                if sc == "good" and scheme == "light":
                    page.click("button.primary")
                    page.wait_for_selector(".speedres", timeout=10000)
                page.screenshot(path=str(OUT / f"{sc}-{scheme}.png"))
                page.close()
    print("saved", flush=True)
    os._exit(0)


if __name__ == "__main__":
    main()
