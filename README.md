# SumCtrl for Linux phones

[![Tests](https://github.com/VoidedKN0X/SumCtrl-Linux/actions/workflows/ci.yml/badge.svg?branch=main&event=push)](https://github.com/VoidedKN0X/SumCtrl-Linux/actions/workflows/ci.yml) [![Latest release](https://img.shields.io/github/v/release/VoidedKN0X/SumCtrl-Linux?label=release)](https://github.com/VoidedKN0X/SumCtrl-Linux/releases/latest) [![License: GPL-3.0](https://img.shields.io/badge/license-GPL--3.0-blue)](LICENSE)

**An offline calculator, unit converter and work-tools app for postmarketOS / Phosh.**

The Linux port of [SumCtrl](https://github.com/VoidedKN0X/SumCtrl) for Android: the same app, written
natively in Rust with GTK 4 and libadwaita (no emulation, no web view). A calculator with exact decimal
maths, a scientific keypad, history, a unit converter and tools for everyday shop sums: VAT, discounts,
margins, instalments and percentages. It never goes online.

Part of the Ctrl series by VKNXWorks.

## Screenshots

<p><img src="data/screenshots/1-calculator.png" width="200" alt="The calculator"> <img src="data/screenshots/2-tools.png" width="200" alt="Everyday tools"> <img src="data/screenshots/3-loan.png" width="200" alt="Loan table"></p>

## Features

- **Works fully offline.** SumCtrl has no network code at all and never connects to anything. Everything
  stays on your phone
- **Exact decimal maths:** 0.1 + 0.2 is 0.3, and money sums never pick up rounding noise (34 significant
  digits inside, like the Android app's `BigDecimal`). Results show 12 significant digits, and whole
  numbers of up to 15 digits in full, with scientific notation for very big or very small numbers
- **Live result** under your sum while you type, proper order of operations, brackets that close
  themselves at the end, and multiplication without a sign (`2π`, `3(4+1)`)
- **Shop-style percentages:** `200 + 21%` is 242, `200 − 10%` is 180, `50%` is 0.5
- **Scientific keys** (folded away until you need them with **SCI**): sin, cos, tan and their inverses in
  degrees or radians (**DEG/RAD**), ln, log, eˣ, 10ˣ, √, x², x³, xʸ, factorial, π, e and Ans
- **History** of finished sums, kept only on your phone (encrypted). Tap one to use its result again, add a
  note to it, remove one or clear them all, or turn history off. **Export** the whole history as a CSV file
  for a spreadsheet
- **Cursor editing:** tap anywhere in the sum to put the cursor there and type, delete or change a number
  in the middle
- **Memory keys** (MC, MR, M+, M−) and **named values** (**x=**): save a result under a name like `rate`
  and use it in later sums with every digit it was saved with. Kept encrypted on your phone
- **Calculate from other apps:** copy (or select) a sum like `12,50 + 3,20` in any app and choose
  **Calculate copied text** on SumCtrl's icon (long-press it in the app grid), or run
  `sumctrl --calculate "12,50 + 3,20"`: a small pop-up shows the answer, with **Copy**. With `--replace`,
  **Replace** prints the answer for the script that asked, to put in place of the selection
- **Copy a result** by long-pressing it. Backspace on the display; long-press it to clear everything. A
  hardware keyboard types too (digits, + − * / ^ % ! ( ), Enter, Backspace, Delete)
- **Unit converter** with 15 categories: length, weight, volume, temperature, area, speed, data (kB/MB/GB
  and KiB/MiB/GiB), time, pressure (bar, psi), energy, power (kW, PS, hp), fuel use (L/100 km, km/L, mpg),
  angles, torque (N·m, kgf·m, lbf·ft) and frequency (Hz, rpm), with every unit of the category listed at once
- **Work tools:** VAT (add or remove 21 %, 12 %, 6 % or your own rate), discounts with an extra discount on
  top, margin and markup, instalments with interest, percentages (X % of Y, what percent, percentage
  change), statistics on a typed or pasted list (average, median, sum, lowest, highest, standard deviation), tip and split, date difference (days, weeks, months, workdays), a month-by-month loan table, and
  currency conversion with a rate you type
- **Programmer mode:** 64-bit whole numbers in hex, decimal, octal and binary at once, with AND, OR, XOR,
  NOT, shifts and mod
- **Numbers your way:** decimal comma or point (or follow your phone), thousands grouping, and your
  currency for the work tools. Number fields take a comma or a period either way
- **Vibrate on key press** through feedbackd, like Android's key ticks, with a switch in Settings. Tabs and switches tick too, with a firmer vibration when you hold a result to copy it and after a wrong PIN. They follow the phone's own feedback setting: on silent nothing vibrates
- **Export and import your settings** as a file (never the history, memory, named values or the app lock),
  in the same format as the Android app's, so a file moves between the two
- **App lock** with its own PIN (at least 6 digits, PBKDF2 with 600,000 rounds, wrong-PIN waits that
  survive restarts) and optional fingerprint unlock through fprintd; lock again as soon as you leave, after
  1, 5 or 15 minutes or 1 hour away, or only when the app restarts. "Forgot PIN?" deletes the history,
  memory, named values and settings and turns the lock off
- **Private by default:** the history and the memory and named values live in `~/.local/share/sumctrl`,
  readable only by you, and are encrypted by SumCtrl itself (AES-256-GCM, with a key kept in the keyring).
  A file that can't be opened is set aside, never overwritten, and comes back when it can be opened again
- **English, Dutch, French and German**, following the phone's language
- **Ctrl Tonal look**, as in SumCtrl for Android: every screen built from deep tones of one colour
  family (soft light ones in light mode), the keypad in those tones with **=** in the accent, cards and
  settings lists as solid rounded blocks one tone above the background with icons in small tiles, and the
  floating pill tab bar (see-through in the bar tone over a blur of what scrolls under it; the selected tab on a soft accent pill with its name).
  Dark and light follow Phosh's dark-style setting or your choice (System, Light, Dark, Black with a
  true-black background). The tones come from the phone's accent colour ("Colour from wallpaper", on by
  default) or from SumCtrl's own violet; **Reduce transparency** makes the tab bar solid and blurs nothing. The phone's own fonts (its monospace font for numbers and keys). Landscape puts the
  scientific keys beside the keypad, and the tabs move to the header on wide screens
- A hidden easter egg or two

## Install

**With apk (recommended).** Add the [Ctrl apk repository](https://github.com/VoidedKN0X/ctrl-apk) to the phone once (three commands, in its README), then:

```sh
sudo apk add sumctrl
```

It installs in `/usr` with everything it needs, and updates with the rest of the system (`sudo apk upgrade`, or GNOME Software's updates).

**Or by hand, from a release:**

On the phone (postmarketOS / Alpine edge, aarch64), the packages it uses (they come with Phosh):

```sh
sudo apk add gtk4.0 libadwaita gnome-keyring
```

Then download `SumCtrl-Linux-<version>-aarch64-alpine.tar.gz` from the releases, and:

```sh
tar -xzf SumCtrl-Linux-*-aarch64-alpine.tar.gz
cd SumCtrl-Linux-*-aarch64-alpine
sh install.sh
```

It installs into `~/.local` (no root). Open SumCtrl from the app grid; long-press its icon for **Calculate
copied text**, **Convert** and **Tools**. Fingerprint unlock needs fprintd with an enrolled finger, key
vibration needs feedbackd (both are part of postmarketOS's Phosh).

## Built by GitHub

**Built by GitHub, not on a personal computer.** Releases are built by [GitHub Actions](.github/workflows/ci.yml)
from the code in this repository, natively on aarch64 in Alpine edge, after the tests pass; the job that
builds has no secrets and the job that publishes runs none of the app's code.

**Check a download.** Compare `sha256sum SumCtrl-Linux-<version>-aarch64-alpine.tar.gz` with the SHA-256 in
the release notes, and check where it was built with the [GitHub CLI](https://cli.github.com/):
`gh attestation verify SumCtrl-Linux-<version>-aarch64-alpine.tar.gz -R VoidedKN0X/SumCtrl-Linux --signer-workflow VoidedKN0X/ctrl-apk/.github/workflows/app-release.yml`
(the release workflow is shared by all Ctrl apps and lives in the Ctrl apk repository).

## Privacy

SumCtrl never goes online: it has no network code, no server of its own and no analytics. The links on the You page open in your browser, only when you tap them.

## Security

Found a security problem? Please don't open a public issue: [report it privately](https://github.com/VoidedKN0X/SumCtrl-Linux/security/advisories/new). [SECURITY.md](SECURITY.md) says what counts, which versions get fixes and how releases are built and protected.

## What can't exist on Phosh

**Hide in screenshots** and **Hide in recent apps**: Wayland compositors give apps no way to keep their
window out of screenshots or the app switcher, so those two switches are left out (a settings file from
Android that has them on is still imported, without them). **"Calculate" in the text-selection menu of
other apps** doesn't exist on Linux: it maps to the app-grid action and `sumctrl --calculate`, which read
the copied (or selected) text, and putting the answer in place of the selection maps to `--replace`.
Because a copied text on Wayland lives in the app that copied it, SumCtrl stays running without a window
after **Copy** until something else is copied (at most 30 minutes). **The phone's screen lock for "Forgot
PIN?"**: there is no API for apps to ask for it, so the system asks for your phone's password instead. **Android's
Keystore** maps to the keyring (gnome-keyring). **Per-app language** is an Android setting; SumCtrl follows
the phone's language. **Colours from
the wallpaper**: Phosh offers an accent colour, not a wallpaper palette, so the tones are worked out from
that accent the way the Android app does from its own colour.

## Development

Building from source and testing: [DEVELOPMENT.md](DEVELOPMENT.md).

## Support the project

SumCtrl is free and open source. If it's useful to you, you can support development on [GitHub Sponsors](https://github.com/sponsors/VoidedKN0X). Bugs and ideas are welcome in the [issue tracker](https://github.com/VoidedKN0X/SumCtrl-Linux/issues). Starring the repo helps too.

## The Ctrl series

Native apps for self-hosted services and everyday tools, all with the same design. Most of them exist for Android and for Linux phones (postmarketOS / Phosh). The Android apps install from their Releases page or the [CtrlF-Droid](https://github.com/VoidedKN0X/CtrlF-Droid) F-Droid repo, the Linux apps with apk from the [Ctrl apk repository](https://github.com/VoidedKN0X/ctrl-apk).

| App | What it's for | Android | Linux |
| --- | --- | --- | --- |
| AdCtrl | Control your AdGuard Home DNS server | [AdCtrl](https://github.com/VoidedKN0X/AdCtrl) | [AdCtrl-Linux](https://github.com/VoidedKN0X/AdCtrl-Linux) |
| ArrCtrl | Radarr, Sonarr, Prowlarr, Bazarr, qBittorrent, autobrr and Cleanuparr in one app | [ArrCtrl](https://github.com/VoidedKN0X/ArrCtrl) | [ArrCtrl-Linux](https://github.com/VoidedKN0X/ArrCtrl-Linux) |
| AskCtrl | Chat with Claude, OpenAI and your own AI servers, with your own keys | [AskCtrl](https://github.com/VoidedKN0X/AskCtrl) | [AskCtrl-Linux](https://github.com/VoidedKN0X/AskCtrl-Linux) |
| AuthCtrl | Offline two-factor authenticator with an encrypted vault | [AuthCtrl](https://github.com/VoidedKN0X/AuthCtrl) | [AuthCtrl-Linux](https://github.com/VoidedKN0X/AuthCtrl-Linux) |
| BeamCtrl | TV remote for phones with an IR blaster | [BeamCtrl](https://github.com/VoidedKN0X/BeamCtrl) | – |
| BinCtrl | Waste collection calendar for Belgium, with reminders | [BinCtrl](https://github.com/VoidedKN0X/BinCtrl) | [BinCtrl-Linux](https://github.com/VoidedKN0X/BinCtrl-Linux) |
| CallCtrl | Phone app: dialer, call history and in-call screen | [CallCtrl](https://github.com/VoidedKN0X/CallCtrl) | – |
| CameraCtrl | Private camera with RAW (DNG) on every lens | [CameraCtrl](https://github.com/VoidedKN0X/CameraCtrl) | [CameraCtrl-Linux](https://github.com/VoidedKN0X/CameraCtrl-Linux) |
| ChatCtrl | Matrix chat client for matrix.org and self-hosted Synapse | [ChatCtrl](https://github.com/VoidedKN0X/ChatCtrl) | [ChatCtrl-Linux](https://github.com/VoidedKN0X/ChatCtrl-Linux) |
| ClockCtrl | Alarms, timers, stopwatch and world clock | [ClockCtrl](https://github.com/VoidedKN0X/ClockCtrl) | [ClockCtrl-Linux](https://github.com/VoidedKN0X/ClockCtrl-Linux) |
| ContactCtrl | Contacts: browse, edit, import and export | [ContactCtrl](https://github.com/VoidedKN0X/ContactCtrl) | – |
| CordCtrl | Unofficial, native Discord client | [CordCtrl](https://github.com/VoidedKN0X/CordCtrl) | [CordCtrl-Linux](https://github.com/VoidedKN0X/CordCtrl-Linux) |
| CraftyCtrl | Manage Minecraft servers on Crafty Controller | [CraftyCtrl](https://github.com/VoidedKN0X/CraftyCtrl) | [CraftyCtrl-Linux](https://github.com/VoidedKN0X/CraftyCtrl-Linux) |
| DateCtrl | Calendar for the calendars on your phone and your accounts | [DateCtrl](https://github.com/VoidedKN0X/DateCtrl) | [DateCtrl-Linux](https://github.com/VoidedKN0X/DateCtrl-Linux) |
| DiagCtrl | Offline phone tests and reports | [DiagCtrl](https://github.com/VoidedKN0X/DiagCtrl) | – |
| DocCtrl | Private, offline viewer for PDFs, e-books and comics | [DocCtrl](https://github.com/VoidedKN0X/DocCtrl) | [DocCtrl-Linux](https://github.com/VoidedKN0X/DocCtrl-Linux) |
| FilesCtrl | File manager with NFS, SMB, SFTP, FTP and WebDAV | [FilesCtrl](https://github.com/VoidedKN0X/FilesCtrl) | [FilesCtrl-Linux](https://github.com/VoidedKN0X/FilesCtrl-Linux) |
| FluxCtrl | Native Fluxer chat client with voice and video calls | [FluxCtrl](https://github.com/VoidedKN0X/FluxCtrl) | [FluxCtrl-Linux](https://github.com/VoidedKN0X/FluxCtrl-Linux) |
| FrigateCtrl | Watch and review your Frigate NVR cameras | [FrigateCtrl](https://github.com/VoidedKN0X/FrigateCtrl) | [FrigateCtrl-Linux](https://github.com/VoidedKN0X/FrigateCtrl-Linux) |
| GalleryCtrl | Private, offline gallery with an encrypted vault | [GalleryCtrl](https://github.com/VoidedKN0X/GalleryCtrl) | [GalleryCtrl-Linux](https://github.com/VoidedKN0X/GalleryCtrl-Linux) |
| HomeCtrl | Native app for your Home Assistant | [HomeCtrl](https://github.com/VoidedKN0X/HomeCtrl) | [HomeCtrl-Linux](https://github.com/VoidedKN0X/HomeCtrl-Linux) |
| ImmichCtrl | Photos and backup for your Immich server | [ImmichCtrl](https://github.com/VoidedKN0X/ImmichCtrl) | [ImmichCtrl-Linux](https://github.com/VoidedKN0X/ImmichCtrl-Linux) |
| JellyCtrl | Movies, shows, music and Live TV from Jellyfin | [JellyCtrl](https://github.com/VoidedKN0X/JellyCtrl) | [JellyCtrl-Linux](https://github.com/VoidedKN0X/JellyCtrl-Linux) |
| LijnCtrl | Live De Lijn bus and tram departures | [LijnCtrl](https://github.com/VoidedKN0X/LijnCtrl) | [LijnCtrl-Linux](https://github.com/VoidedKN0X/LijnCtrl-Linux) |
| LinkCtrl | Connect your phone and computer (KDE Connect) | [LinkCtrl](https://github.com/VoidedKN0X/LinkCtrl) | [LinkCtrl-Linux](https://github.com/VoidedKN0X/LinkCtrl-Linux) |
| LumenCtrl | Private, offline photo and video editor | [LumenCtrl](https://github.com/VoidedKN0X/LumenCtrl) | [LumenCtrl-Linux](https://github.com/VoidedKN0X/LumenCtrl-Linux) |
| MailCtrl | Email for Gmail and Proton Mail | [MailCtrl](https://github.com/VoidedKN0X/MailCtrl) | [MailCtrl-Linux](https://github.com/VoidedKN0X/MailCtrl-Linux) |
| MapsCtrl | Private, offline maps and navigation | [MapsCtrl](https://github.com/VoidedKN0X/MapsCtrl) | [MapsCtrl-Linux](https://github.com/VoidedKN0X/MapsCtrl-Linux) |
| MemoCtrl | Notes on your Memos server | [MemoCtrl](https://github.com/VoidedKN0X/MemoCtrl) | [MemoCtrl-Linux](https://github.com/VoidedKN0X/MemoCtrl-Linux) |
| NaviCtrl | Music player for Navidrome servers | [NaviCtrl](https://github.com/VoidedKN0X/NaviCtrl) | [NaviCtrl-Linux](https://github.com/VoidedKN0X/NaviCtrl-Linux) |
| NtfyCtrl | Shared ntfy push service for the Ctrl apps, with topics and history | – | [NtfyCtrl-Linux](https://github.com/VoidedKN0X/NtfyCtrl-Linux) |
| PaperCtrl | Scan and browse documents on Paperless-ngx | [PaperCtrl](https://github.com/VoidedKN0X/PaperCtrl) | [PaperCtrl-Linux](https://github.com/VoidedKN0X/PaperCtrl-Linux) |
| PrintCtrl | Bambu Lab printers through Bambuddy, and Spoolman spools | [PrintCtrl](https://github.com/VoidedKN0X/PrintCtrl) | [PrintCtrl-Linux](https://github.com/VoidedKN0X/PrintCtrl-Linux) |
| ProxCtrl | Manage your Proxmox VE server | [ProxCtrl](https://github.com/VoidedKN0X/ProxCtrl) | [ProxCtrl-Linux](https://github.com/VoidedKN0X/ProxCtrl-Linux) |
| RecorderCtrl | Private, offline voice recorder | [RecorderCtrl](https://github.com/VoidedKN0X/RecorderCtrl) | [RecorderCtrl-Linux](https://github.com/VoidedKN0X/RecorderCtrl-Linux) |
| ReelCtrl | Video and music player for the files on your phone and network streams | [ReelCtrl](https://github.com/VoidedKN0X/ReelCtrl) | [ReelCtrl-Linux](https://github.com/VoidedKN0X/ReelCtrl-Linux) |
| RideCtrl | Offline maintenance, fuel and mod log for your vehicles | [RideCtrl](https://github.com/VoidedKN0X/RideCtrl) | [RideCtrl-Linux](https://github.com/VoidedKN0X/RideCtrl-Linux) |
| SeerrCtrl | Request movies and shows on Seerr / Jellyseerr | [SeerrCtrl](https://github.com/VoidedKN0X/SeerrCtrl) | [SeerrCtrl-Linux](https://github.com/VoidedKN0X/SeerrCtrl-Linux) |
| SendCtrl | Send files and text to nearby devices with LocalSend | [SendCtrl](https://github.com/VoidedKN0X/SendCtrl) | [SendCtrl-Linux](https://github.com/VoidedKN0X/SendCtrl-Linux) |
| ShutterCtrl | Remote control and photo transfer for Canon cameras | [ShutterCtrl](https://github.com/VoidedKN0X/ShutterCtrl) | – |
| SkyCtrl | Weather, air quality, pollen and warnings for your places | [SkyCtrl](https://github.com/VoidedKN0X/SkyCtrl) | [SkyCtrl-Linux](https://github.com/VoidedKN0X/SkyCtrl-Linux) |
| SoundCtrl | JBL headphones and speakers, without the account | [SoundCtrl](https://github.com/VoidedKN0X/SoundCtrl) | – |
| **SumCtrl** (this app) | Offline calculator, unit converter and work tools | [SumCtrl](https://github.com/VoidedKN0X/SumCtrl) | [SumCtrl-Linux](https://github.com/VoidedKN0X/SumCtrl-Linux) |
| SynapseCtrl | Administer your Matrix Synapse server | [SynapseCtrl](https://github.com/VoidedKN0X/SynapseCtrl) | [SynapseCtrl-Linux](https://github.com/VoidedKN0X/SynapseCtrl-Linux) |
| TalkCtrl | Cardo intercom settings, radio and updates | [TalkCtrl](https://github.com/VoidedKN0X/TalkCtrl) | – |
| TapoCtrl | Tapo plugs, bulbs and cameras on your home network | [TapoCtrl](https://github.com/VoidedKN0X/TapoCtrl) | [TapoCtrl-Linux](https://github.com/VoidedKN0X/TapoCtrl-Linux) |
| TextCtrl | Private SMS and MMS messaging | [TextCtrl](https://github.com/VoidedKN0X/TextCtrl) | – |
| TrueCtrl | Monitor and manage your TrueNAS server | [TrueCtrl](https://github.com/VoidedKN0X/TrueCtrl) | [TrueCtrl-Linux](https://github.com/VoidedKN0X/TrueCtrl-Linux) |
| TubeCtrl | YouTube without ads, with SponsorBlock, Return YouTube Dislike and DeArrow | [TubeCtrl](https://github.com/VoidedKN0X/TubeCtrl) | [TubeCtrl-Linux](https://github.com/VoidedKN0X/TubeCtrl-Linux) |
| VaultCtrl | Bitwarden and Vaultwarden password manager | [VaultCtrl](https://github.com/VoidedKN0X/VaultCtrl) | [VaultCtrl-Linux](https://github.com/VoidedKN0X/VaultCtrl-Linux) |
| WakeCtrl | Keep the screen awake, per app or while charging | [WakeCtrl](https://github.com/VoidedKN0X/WakeCtrl) | – |
| WrtCtrl | Manage your OpenWrt router | [WrtCtrl](https://github.com/VoidedKN0X/WrtCtrl) | [WrtCtrl-Linux](https://github.com/VoidedKN0X/WrtCtrl-Linux) |

## License

GPL-3.0, like SumCtrl.
