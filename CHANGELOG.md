# Changelog

What changed in each release of SumCtrl for Linux, newest first. Every release on the [Releases page](https://github.com/VoidedKN0X/SumCtrl-Linux/releases) has the same notes, with the download and its SHA-256.

This file follows the release list in the app's AppStream metadata (`data/com.vknxworks.SumCtrl.metainfo.xml`), which is what GNOME Software shows.

## v1.0.14 (2026-12-25)

What is written to the history while this phone's keyring doesn't answer is an ordinary file until the keyring answers; it is now encrypted as soon as it does, instead of with the next sum or start. **Fixed:** the keys of the PIN page stay in place while its text changes; at large text, taps could miss. **New:** short vibrations on tabs, switches and PIN keys, and a firmer one for a wrong PIN, in the same places as on Android. They follow the phone's own feedback setting. Not tried: fingerprint, and whether the vibrations are felt.

## v1.0.13 (2026-12-25)

Security: a damaged or missing file of the app lock no longer opens SumCtrl: the lock has a second copy of its file and also asks the phone's keyring. While the app is locked, open menus and windows are hidden too. Settings or history that can't be read are kept as a copy and told once, and what can still be read stays. A sum or a setting that can't be saved, for example on a full phone, is told, and is saved with the next one when there is room. "Forgot PIN?" only takes the lock off when the history, the settings and every copy are gone; the cases where something can't be deleted were tested automatically, not on a phone.

## v1.0.12 (2026-12-24)

"Forgot PIN?" says exactly what is erased and asks twice, after your phone's password. After wrong PINs, a wait that is over no longer starts again when you open SumCtrl again. If the phone's keyring doesn't answer, SumCtrl says so instead of counting your PIN as wrong. Dutch, French and German texts in the app store and the launcher.

## v1.0.11 (2026-12-23)

New under Tools: Statistics. Type or paste a list of numbers for the average, median, sum, lowest, highest and standard deviation. Results also stay readable at large text.

## v1.0.10 (2026-12-23)

If "Forgot PIN?" is interrupted, SumCtrl now finishes it at the next start, before anything shows.

## v1.0.9 (2026-12-23)

"Forgot PIN?" now deletes your history and settings first and takes the app lock off last; if something can't be deleted, the lock stays on. The French PIN screen fits, and long messages are no longer cut off with large text.

## v1.0.8 (2026-12-22)

The converter has torque (N·m, kgf·m, lbf·ft, lbf·in) and frequency (Hz to GHz, rpm, rad/s). Tapping the tab you are on scrolls back to the top; messages at the bottom wrap instead of being cut off.

## v1.0.7 (2026-12-18)

The app lock is harder to get around: the PIN is also tied to a secret in the phone's keyring, the lock stays on when its settings file is removed, the app locks when the phone's screen locks. PINs of 10 to 12 digits fit on the lock screen. Messages appear above the tab bar.

## v1.0.6 (2026-12-16)

Final review on a real phone: layout and text fixes (labels no longer cut off, in all four languages), lower idle CPU use where found, and screenshots for GNOME Software. Details in the commits.

## v1.0.5 (2026-12-15)

The floating tab bar sits lower: 12 px above the bottom edge instead of higher up, with lists, mini player, buttons and toasts moved along.

## v1.0.4 (2026-12-15)

Fixes from a security review and testing on a real phone: the app lock checks one PIN at a time (also for Enter on a keyboard), plus app-specific fixes listed in the commits.

## v1.0.3 (2026-12-15)

Full review: memory leaks fixed, lower idle battery use, smoother scrolling with the Android blur, text grows with the system text size, no keyboard popping up on page open, a "Run in the background" switch where the app can run in the background, translations and dates in your language, and many smaller look and stability fixes.

## v1.0.2 (2026-12-14)

Screens line up with the Android app: content and top bars 20 px from both edges, no doubled top bar padding.

## v1.0.1 (2026-12-14)

The Ctrl Tonal look of the Android app: colours from one tone (colour from the system accent by default), floating tab bar, new cards and top bars, new app icon, system fonts.

## v1.0.0 (2026-12-13)

First release.
