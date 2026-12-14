# SumCtrl for Linux phones

**An offline calculator, unit converter and work-tools app for postmarketOS / Phosh.**

The Linux port of [SumCtrl](https://github.com/VoidedKN0X/SumCtrl) for Android: the same app, written
natively in Rust with GTK 4 and libadwaita (no emulation, no web view). A calculator with exact decimal
maths, a scientific keypad, history, a unit converter and tools for everyday shop sums: VAT, discounts,
margins, instalments and percentages. It never goes online.

Part of the Ctrl series by VKNXWorks.

## Features

- **Works fully offline.** SumCtrl has no network code at all and never connects to anything. Everything
  stays on your phone
- **Exact decimal maths:** 0.1 + 0.2 is 0.3, and money sums never pick up rounding noise (34 significant
  digits inside, like the Android app's `BigDecimal`). Results show 12 significant digits, with scientific
  notation for very big or very small numbers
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
- **Unit converter** with 13 categories: length, weight, volume, temperature, area, speed, data (kB/MB/GB
  and KiB/MiB/GiB), time, pressure (bar, psi), energy, power (kW, PS, hp), fuel use (L/100 km, km/L, mpg)
  and angles, with every unit of the category listed at once
- **Work tools:** VAT (add or remove 21 %, 12 %, 6 % or your own rate), discounts with an extra discount on
  top, margin and markup, instalments with interest, percentages (X % of Y, what percent, percentage
  change), tip and split, date difference (days, weeks, months, workdays), a month-by-month loan table, and
  currency conversion with a rate you type
- **Programmer mode:** 64-bit whole numbers in hex, decimal, octal and binary at once, with AND, OR, XOR,
  NOT, shifts and mod
- **Numbers your way:** decimal comma or point (or follow your phone), thousands grouping, and your
  currency for the work tools. Number fields take a comma or a period either way
- **Vibrate on key press** through feedbackd, like Android's key ticks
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
- **Ctrl Tonal look**, as in SumCtrl 0.11 for Android: every screen built from deep tones of one colour
  family (soft light ones in light mode), the keypad in those tones with **=** in the accent, cards and
  settings lists as solid rounded blocks one tone above the background with icons in small tiles, and the
  floating pill tab bar (see-through in the bar tone over a blur of what scrolls under it; the selected tab on a soft accent pill with its name).
  Dark and light follow Phosh's dark-style setting or your choice (System, Light, Dark, Black with a
  true-black background). The tones come from the phone's accent colour ("Colour from wallpaper", on by
  default) or from SumCtrl's own violet; **Reduce transparency** makes the tab bar solid and blurs nothing. Switches tick
  through feedbackd. The phone's own fonts (its monospace font for numbers and keys). Landscape puts the
  scientific keys beside the keypad, and the tabs move to the header on wide screens
- A hidden easter egg or two

## Install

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

## Build

On a PC, cross-compiled for the phone (nothing is built on the phone):

```sh
scripts/make-sysroot.sh                          # once: the phone's libraries (Alpine aarch64)
scripts/build-phone.sh --release                 # cross-build for the phone
scripts/make-release.sh                          # the release tarball
PHONE=user@172.16.42.1 scripts/install-phone.sh  # build and install into the phone's ~/.local
SUMCTRL_DATA=/tmp/sum-test cargo run             # run on this computer with test data
cargo test                                       # the unit tests (including the Android app's, ported)
python3 -I scripts/i18n.py table . <android-res> # the translation tables from the Android app's strings
```

For checking on a device: `SUMCTRL_TEST=1` runs as a separate app (its own app id and keyring items), so
it never talks to your running SumCtrl, `SUMCTRL_DATA=<dir>` keeps everything in a test folder,
`SUMCTRL_NO_KEYRING=1` leaves the keyring alone, `SUMCTRL_TAB=convert|tools`,
`SUMCTRL_PAGE=you|settings|history|values|lockon|tool:<vat|loan|…>`, `SUMCTRL_KEYS="12+3="` types keys
at start, `SUMCTRL_FORM="amount=100,rate=6"` fills a tool's fields, and `SUMCTRL_AUTO=copy|replace`
presses that button in the Calculate pop-up. `SUMCTRL_TEST_FRAMES=12` scrolls the visible list for 4 s
after 12 s and prints the frame times (`CTRL_BLUR=0` turns the blur behind the tab bar off,
`CTRL_BLUR_RADIUS=<px>` changes its radius).

## Licence

GPL-3.0, like SumCtrl.

## What can't exist on Phosh

**Hide in screenshots** and **Hide in recent apps**: Wayland compositors give apps no way to keep their
window out of screenshots or the app switcher, so those two switches are left out (a settings file from
Android that has them on is still imported, without them). **"Calculate" in the text-selection menu of
other apps** doesn't exist on Linux: it maps to the app-grid action and `sumctrl --calculate`, which read
the copied (or selected) text, and putting the answer in place of the selection maps to `--replace`.
Because a copied text on Wayland lives in the app that copied it, SumCtrl stays running without a window
after **Copy** until something else is copied (at most 30 minutes). **The phone's screen lock for "Forgot
PIN?"**: there is no API for apps to ask for it, so the reset is confirmed in the app. **Android's
Keystore** maps to the keyring (gnome-keyring). **Per-app language** is an Android setting; SumCtrl follows
the phone's language. **Colours from
the wallpaper**: Phosh offers an accent colour, not a wallpaper palette, so the tones are worked out from
that accent the way the Android app does from its own colour.
