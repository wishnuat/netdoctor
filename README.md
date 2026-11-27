# Netdoctor

> **Archived: Netdoctor is now part of [Slowpoke](https://github.com/wishnuat/slowpoke)**, which answers "why is my PC
> *or* my internet slow?" in one tray app. The network diagnosis below lives on there, unchanged, as `src-tauri/src/net/`.

[![CI](https://github.com/wishnuat/netdoctor/actions/workflows/ci.yml/badge.svg)](https://github.com/wishnuat/netdoctor/actions/workflows/ci.yml)

**"Why is my internet slow?" Netdoctor answers in one sentence and points at the broken link: your Wi-Fi, your
router, your internet provider, or DNS. It also remembers the bad moments you weren't watching.**

![Netdoctor tutorial: healthy connection, weak Wi-Fi, provider trouble, history, speed test](docs/netdoctor-demo.gif)

[Watch the tutorial in full quality (MP4)](docs/netdoctor-demo.mp4). It was recorded headlessly from the real UI
with a mocked backend and fictional data; see `demo-video/`.

When the internet "feels slow", the usual tools don't help much:
- **Speed tests measure, they don't diagnose.** "12 Mbps" doesn't tell you whether to move closer to the router,
  restart it, or call your provider
- **Problems are intermittent.** When the video call froze at 10:14, nothing was recording, and by the time you run
  a test everything looks fine
- **The clues are scattered.** `ping`, `tracert`, `netsh wlan show interfaces` and the four bars on the Wi-Fi icon
  each show one piece, in technical terms

Netdoctor tests each hop of the path separately, blames the first one that's unhealthy, and says what to do about it.

| Weak Wi-Fi | Provider trouble |
|---|---|
| ![Weak Wi-Fi: the Wi-Fi hop is marked as the culprit](docs/wifi-light.png) | ![Provider trouble: Wi-Fi and router are fine, the internet hop is to blame](docs/isp-dark.png) |

## Features

- **A plain-language verdict** with advice you can act on: "Weak Wi-Fi signal (28 %). Move closer to the router.
  Your laptop is on 2.4 GHz: if your router offers a 5 GHz network, it's usually much faster nearby."
- **The path, hop by hop**: This PC → Wi-Fi or Ethernet → Router → Internet → DNS. Each hop is coloured, and the
  one to blame is marked **here**
- **Diagnosis by layer**, walking outward, so a weak Wi-Fi signal isn't mistaken for a bad provider:
  - **Wi-Fi**: signal quality, RSSI, band, channel and negotiated link rate (Ethernet: link speed)
  - **Router**: latency, jitter and packet loss to the default gateway. Routers that ignore ping are recognised
  - **Internet**: the same stats to 1.1.1.1. If ping is blocked but DNS works, it isn't reported as an outage
  - **DNS**: lookup time and failures straight against your configured DNS server (bypassing Windows' own cache), rotating popular names
  - **Busy connection**: heavy local traffic (a download, update or cloud sync) is blamed instead of the provider
- **History and bad moments.** A 7-day chart of internet and router latency with packet loss. Problems lasting
  15 s or more are recorded with the hop that caused them, so "it was bad at 10:14" has an answer
- **Speed test on demand**: about 25 MB from Cloudflare's speed endpoint, with the data use stated on the button
- **Tray indicator.** The icon turns green, amber or red, and the tooltip shows the verdict

## Featherweight by design

Measured on an i7-1265U laptop with the window closed (Netdoctor in the tray):

| | Netdoctor | Budget |
|---|---|---|
| CPU | **0.01 % of the machine** (checking every 3 s) | < 0.5 % |
| Memory | **3.6 MB** private, 1 process | < 30 MB |
| Network | one ping to the router and one to 1.1.1.1 every 3 s, one DNS lookup every 15 s (≈ 70 bytes/s) | |

How:
- **Native probes in Rust**, no admin rights: `GetIpForwardTable2` for the default route, `GetIfTable2` for the
  interface and its traffic counters, `WlanQueryInterface` for Wi-Fi details, `IcmpSendEcho2` for ping, and a raw
  UDP DNS query to the system's DNS server
- **Sliding windows** of 10 pings per hop, so one lost packet isn't an alarm. Changing networks resets them
- **The window is created on demand and destroyed on close**, so the WebView2 engine only exists while you're
  looking. The footer shows Netdoctor's own cost live
- **History is 20 bytes per sample**, in one file per day, kept for 7 days

## Architecture

```
monitor thread (3 s)
  route   GetIpForwardTable2 → default gateway + interface
  link    wlanapi (signal, RSSI, channel, rate) | GetIfTable2 (type, speed, octets)
  ping    IcmpSendEcho2 → gateway, 1.1.1.1 (10-sample windows: latency, jitter, loss)
  dns     UDP query to the system DNS server every 15 s
  └─▶ verdict (pure, unit-tested) ─▶ tray icon + tooltip ─▶ history (20-byte records, bad-moment detection)
React UI (only while open): get_now · get_timeline · speed_test
```

What Netdoctor deliberately doesn't do (yet): per-app bandwidth (Windows needs administrator rights / ETW for it),
traceroute beyond the router, changing network settings, IPv6-only networks.

## Development

```bash
npm install
npm run tauri dev
npm run tauri build      # installer → src-tauri/target/release/bundle/nsis/
cd src-tauri && cargo test   # verdict + history unit tests, plus live probes against this PC (skipped offline)
```

`preview/` serves the real UI with the Tauri APIs mocked (fictional data), for screenshots and the demo video.

## Roadmap

- [ ] Per-app bandwidth when run as administrator
- [ ] Traceroute view when the internet hop is to blame
- [ ] Notifications for bad moments while the window is closed
- [ ] Exportable report for your provider's support line

## License

MIT
