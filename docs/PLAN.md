# Netdoctor: Product Plan

> "Why is my internet slow?" Netdoctor answers in one sentence and points at the broken link: your Wi-Fi, your
> router, your internet provider, or DNS. It also remembers the bad moments you weren't watching.

## Problem

- **Speed tests measure, they don't diagnose.** "12 Mbps" doesn't tell you whether to move closer to the router,
  restart it, or call your provider
- **Problems are intermittent.** When the video call froze at 10:14, nothing was recording, and by the time you run
  a test everything is fine
- **The tools are scattered and technical.** `ping`, `tracert`, `netsh wlan show interfaces` and the Wi-Fi icon's
  four bars each show one piece

## Who it's for

Everyone on a laptop or desktop: remote workers, students, gamers, and whoever does IT support for their family.

## Principles

1. **Diagnose by layer.** Test each hop of the path separately (PC → Wi-Fi → router → internet → DNS) and blame
   the first one that's unhealthy
2. **Featherweight.** A native Rust sampler, the window created on demand, and a budget of < 0.5 % CPU and < 30 MB
   in the tray. Probes are tiny (one ICMP echo per target every 3 s, one DNS lookup every 15 s)
3. **Remember.** A 7-day history with detected "bad moments" and their cause
4. **Honest.** Only measure what can be measured without admin rights, and say so (per-app bandwidth needs
   ETW/admin, so the MVP shows total traffic)

## MVP scope

| # | Capability | Acceptance criteria |
|---|---|---|
| 1 | Link layer | Active interface from the default route. Wi-Fi: SSID, signal quality %, RSSI dBm, link rate, channel/band (wlanapi). Ethernet: link speed |
| 2 | Router | ICMP echo to the default gateway every 3 s. Latency, jitter and loss over a 30 s window |
| 3 | Internet | ICMP echo to 1.1.1.1 (anycast) every 3 s, same stats |
| 4 | DNS | Resolve a random cache-busting name every 15 s through the system resolver. Time and failures |
| 5 | Traffic | Total in/out throughput of the active interface (GetIfTable2 octets) |
| 6 | Verdict | Pure, unit-tested: calm / degraded / down, the culprit layer, one-sentence headline, advice |
| 7 | Path diagram | PC → Wi-Fi/Ethernet → Router → Internet → DNS, each hop coloured, the failing hop highlighted |
| 8 | History | 7-day compact ring file; bad moments (≥ 15 s unhealthy) with their cause layer |
| 9 | Speed test | Manual button: about 25 MB download from Cloudflare's speed endpoint, with the data use stated |
| 10 | Tray | Icon coloured by health, tooltip verdict, window on demand, single instance |

### Non-goals (MVP)
Per-app bandwidth (needs admin/ETW), traceroute beyond the gateway, changing network settings, IPv6-only networks.

## Architecture

```
sampler thread (3 s)
  route   GetIpForwardTable2 → default gateway + interface index
  link    wlanapi (current_connection, rssi, channel) | GetIfTable2 (type, speed, octets)
  ping    IcmpSendEcho2 → gateway, 1.1.1.1 (sliding 10-sample windows)
  dns     std resolver on a worker thread with a timeout (every 15 s)
  └─▶ verdict (pure) ─▶ tray icon/tooltip ─▶ history (fixed-size records, day files)
React UI (only while open): get_now · get_timeline · speed_test
```

## Risks

| Risk | Mitigation |
|---|---|
| ICMP blocked by router/ISP | Internet hop also judged by DNS success, and "no reply" is distinguished from timeouts across the window |
| VPN / virtual adapters as default route | Pick the default route with the lowest metric. Show the interface name so it's visible |
| False alarms from one lost packet | Windows of 10 samples; thresholds need sustained loss/latency |
| Data use of the speed test | Manual only, the size is stated on the button |

## Milestones
1. Probes + verdict + history (tests, including live probes)
2. Tray app + UI (path, charts, moments, speed test)
3. Review, README, demo video, installer
