# Changelog

What changed in each release of SumCtrl for Linux, newest first. Every release on the [Releases page](https://github.com/VoidedKN0X/SumCtrl-Linux/releases) has the same notes, with the download and its SHA-256.

This file follows the release list in the app's AppStream metadata (`data/com.vknxworks.SumCtrl.metainfo.xml`), which is what GNOME Software shows.

## v1.0.28 (2027-01-02)

**Improved:** With the phone on its side and the keyboard open, a long title takes one line instead of two, and the field you type in stays in sight in a few more cases.

**Under the hood:** the libraries for the connection to the keyring are up to date.

## v1.0.27 (2027-01-02)

**Improved:** With the phone on its side and the keyboard open, a long title takes one line instead of two, and the field you type in stays in sight in a few more cases.

**Under the hood:** the libraries for the connection to the keyring are up to date.

## v1.0.26 (2027-01-01)

**Tools**
- A number copied with its unit can be pasted into a field: "12,5 %" in a percentage, "1 234,50 €" in an amount. Before, the field refused it

**Calculator**
- With the phone on its side, the room for the sum was counted a little too small

Seen on a PC with the phone's system: "12,5 %" pasted and "7,5 %" typed in the VAT tool; the calculator on its side with five sums, in normal and larger text; 10 pages in German and French on a screen of 360 points; 400 starts. On a Fairphone 6: the update from the version before with a PIN, a wrong and the right PIN, and five locked starts. Not seen on the phone itself: the changed fields

## v1.0.25 (2027-01-01)

**A number and its % stay together.** In texts and results the percent sign no longer moves to the next line on its own.

Seen on a PC with the phone's system: 10 pages in German and French on a screen of 360 points, also with larger text; starting with the app lock's file cut short, missing and damaged: SumCtrl stayed locked; 400 starts, half of them on one processor core and half of them with the app lock on. On a Fairphone 6: the update from the version before with a PIN, a wrong and the right PIN, and five locked starts.

## v1.0.24 (2026-12-31)

**Fixed:** **The programmer calculator can be used with the phone on its side.** There only the values were on the screen and none of the keys. The keys now stand beside the values.

- With large text a long value (such as NOT 0) pushed the digits and "=" off the screen. The values now scroll above the keys.
- Long values break between groups of digits, no longer in the middle of one.
- A file read at the very moment it is saved for the first time no longer counts as damaged.

Tested on a PC with the phone's system, upright and on its side, with normal text and with text twice as large, also on a narrow screen; a missing and a damaged lock file. On a Fairphone 6: the update from 1.0.23 with a PIN, a wrong and the right PIN, the lock after a time away, and the programmer calculator upright with normal and with very large text. Not tried there: the phone on its side.

## v1.0.23 (2026-12-31)

**Fixed:** **Whole numbers up to 15 digits are shown in full.** 123456789 × 987654 gave 121 932 591 483 000 instead of 121 932 591 483 006, and going on with the result counted with the wrong number. The converter did the same from 11 digits.

**A wrong entry no longer counts as 0.** A discount, tip, down payment or interest rate like "5-3" was taken as 0 and gave a result; now the field is marked in red and there is no result until it's right. An empty optional field still counts as 0.

- A long result stays on one line in smaller letters where the screen is narrow or the text large, instead of going on in the middle of a number, and the live result isn't cut off.
- "You divided by zero" can be read whole.
- Large amounts in the loan table stand further apart, and short buttons like "From today" keep their words on one line.
- After a window to save a file, the app could now and then close by itself; that is fixed.

Tested on a PC with the phone's system: long sums typed key by key, going on with a result, the history and its CSV file, the converter, the money tools with wrong and right entries; in a window 360 px wide and on its side, with normal, larger and the largest text, in English, German and French; 400 starts with and without a PIN. On a Fairphone 6: the update from 1.0.22 with a PIN, a wrong and the right PIN, and a long sum.

## v1.0.22 (2026-12-30)

**Fixed: the history and the keyring's password.** When the phone asks for the keyring's password while SumCtrl is open, a sum made in that moment no longer replaces the saved history, and a history you clear in that moment stays empty. You also have two minutes to type that password, and the history then comes back by itself.

**Fixed: "Forgot PIN?" asks the keyring first.** When the keyring stayed shut, the history was already gone although the app lock stayed on. Now nothing is erased until the keyring is open.

**Better: large text.** Long results in the history show all their digits, long sums go over up to four lines, and the table of the loan calculator can be moved sideways instead of running off the screen.

Tested on a Fairphone 6: updating over 1.0.21 with an app PIN, a wrong and a right PIN, five starts from the lock page, and large text. The keyring's question was tried in the same system on a PC, with a password typed after 25 seconds. Turning the phone itself and a finger on the screen were not tried.

## v1.0.21 (2026-12-30)

**PIN:** typed while the phone's keyring still asks for its password, it waits for the answer and says so, instead of failing after a few seconds. The password can be typed at leisure; SumCtrl then opens by itself.

**Very large text:** the names of the fields in the tools can be read whole (two fields side by side now stand below each other), a long result in the converter gets smaller letters instead of a line end in the middle of the number, and the name of the page in the tab bar fits.

Tested on a PC with the phone's system: every page, light and dark, in normal and in very large text, in English, German and French, upright and on its side; the keyring shut, refused, and opened after 25 seconds, with and without a PIN, with the history there again; the PIN page with a keyboard and by touch, "Forgot PIN?" refused and agreed to; 400 starts, half of them locked. On a Fairphone 6: the update from 1.0.20 with a PIN, a wrong and the right PIN, "Forgot PIN?" refused, five starts while locked. Not tried: the phone's own password prompt and fingerprint reader.

## v1.0.20 (2026-12-30)

With the phone on its side, the page for your PIN goes back to its top after a wrong PIN, so you see "Wrong PIN" or how long to wait. Before, that text stayed out of sight when you had scrolled down to the lower digits. Checked on a Fairphone 6 with made-up data and a test build of the same code: updated from 1.0.19 with a PIN, a wrong PIN refused, PIN changed, after a restart the old one is refused and the new one opens. On a PC with the phone's system: the lock page on its side at two text sizes with wrong PINs, the wait and the right PIN, and 100 starts with and without a PIN. Not tried: turning the phone itself, a real finger.

## v1.0.19 (2026-12-30)

**Better:** at a large text size the Programmer page fits the screen. AND, XOR, NOT and mod get smaller letters there, the digits stay big. Before, the page was wider than the screen.

**Better:** long titles, such as "Margin and markup" or the French "Valeurs nommées", go on to a second line at a large text size and are whole.

**Better:** the lock page stays still while you type your PIN with a keyboard, also with the phone on its side, and "Wrong PIN" stays in sight.

**Fixed:** when you close the question for the phone's password after "Forgot PIN?", SumCtrl says that nothing was deleted and you can go on with your PIN.

Checked on a PC with the phone's system: every page at normal and twice the text size, upright in German, French and English and on its side in English (the lock page also in German), the lock page with a wrong and a right PIN, "Forgot PIN?" refused, and 100 starts with and without an app PIN. On a Fairphone 6: updated over 1.0.18 with an app PIN, a wrong PIN refused, the Programmer page and the named values with large text. Not tried: a real finger on the screen, and turning the phone itself.

## v1.0.18 (2026-12-29)

**Better:** Typing with the phone on its side: when the keyboard leaves only a low strip of the window, the number you type and the cursor stay in sight, in the converter and in every tool; the tab bar steps aside meanwhile. A question you type in, such as the name for a saved result, keeps the cursor when the keyboard opens.

A long list of numbers in Statistics has its right height from the first moment, also when the app is opened with the phone on its side.

Checked on a PC with the phone's system: typing in windows as low as the keyboard leaves, all pages upright and on their side at normal and twice the text size, turning back and forth, and 100 starts in a row. Checked on a Fairphone 6: the update from 1.0.17 with an app PIN, changing the PIN (the old one is refused), a sum, converting, Statistics and the loan table, also with large text. Not tried: a real finger on the fingerprint reader, and turning the phone itself.

## v1.0.17 (2026-12-28)

**Better:** with the phone on its side and at a large text size, the whole sum, the keys and the units fit the screen. The keys stay in place while you type, the last digits of a long sum stay visible, and a new text size counts at once.

**Fixed:** a long list of numbers in Statistics is whole again after the phone was turned; before, part of it could be cut off.

**Fixed:** the app PIN and the key of the history survive a change of the phone's keyring service (from gnome-keyring to oo7). Before, a PIN changed after such a switch could end up in the keyring twice. Also closed: in rare cases a check at the start could keep the app from opening (seen in another Ctrl app, not in this one).

Checked on a Fairphone 6: how fast the keys answer, update from 1.0.16 with a PIN, PIN changed, old PIN refused. The pages on their side, turning, and the change of keyring service were checked on a PC with the phone's system.

## v1.0.16 (2026-12-27)

**Better:** The calendar you choose a date in is now in the language of the app; before, its months and weekdays were in English and the week began on Sunday. In "Date difference" the second date is called "Bis", "Tot" or "Au" in German, Dutch and French, no longer by the word for a direction. When you turn on "Unlock with fingerprint" and leave Settings before you touch the reader, the question for your finger ends; before, it went on, and a later touch still turned it on.

Checked on a PC with the phone's system: the calendar and "Date difference" in four languages and three text sizes, and the fingerprint with a stand-in reader. Checked on a Fairphone 6: the update keeps your PIN, a wrong one is refused, the app locks when another app covers it, choosing a day in another month in the calendar (in English), and the lock page in German with very large text. Not tried: a real finger, a screen reader.

## v1.0.15 (2026-12-26)

When your history or a setting can't be saved, SumCtrl says so now, also after you unlock it. A CSV file or a backup that can't be saved leaves the older file as it was.

Turning on "Unlock with fingerprint" asks for your PIN first now, so that nobody else can add a finger as a way in. When a fingerprint is added to or removed from your phone, fingerprint unlock turns off, and the lock page says so.

After this update, SumCtrl asks for your PIN once if you unlock with a fingerprint.

The fingerprint reader is given back when you leave SumCtrl, and the question comes back by itself when you return. The page that asks for your PIN in Settings has a back button now, and when the lock comes on while your PIN is being checked, it stays on.

Changing the PIN: when the app locked between your current and your new PIN and was opened with a fingerprint, it went on without asking for the current one. It starts again there now.

In large text, messages, the buttons in questions and the dots of a long PIN fit the screen. A screen reader now says the name of the delete key on the PIN page.

Checked on a PC with the phone's system: a full storage, large text and the lock at the new PIN. Checked on a Fairphone 6: the update keeps your PIN and asks for it once, then the fingerprint works again; a wrong PIN, changing the PIN and turning the lock off. The fingerprint was tried with a stand-in reader only, not with a real finger.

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

**New:** The converter has torque (N·m, kgf·m, lbf·ft, lbf·in) and frequency (Hz to GHz, rpm, rad/s). Tapping the tab you are on scrolls back to the top; messages at the bottom wrap instead of being cut off.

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
