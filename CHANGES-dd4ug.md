# Changes in sdroxide-dd4ug

Only the changes of this build. Each release also has everything of the
official SDR Oxide version it is based on; its release notes are linked in
each release. Newest first. The release workflow puts the section of the
tag into the release text.

## dd4ug-1.9.0-3

- **RADE station list:** it now shows only the stations within 100 Hz of your
  frequency, not 1 kHz.

## dd4ug-1.9.0-2

- **RADE station list:** the distance is now the second column, right after
  the callsign.
- A click on a station in that list opens the logbook with a new entry for
  it, as a click on its spot does. A click on another station replaces the
  entry, a second click on the same one sets the time and frequency anew.
  The radio is not tuned.
- The station list says so when FreeDV Reporter is switched off. A station
  is no longer green right after its own transmission. A remote client that
  reconnects no longer shows stations that are gone.
- `--freedv-reporter-probe` lists the stations again.

## dd4ug-1.9.0-1

- **The RADE sideband is yours alone.** LSB/USB stays as you set it. It no
  longer changes with the band, and it is on USB after a start. A click on
  a RADE station still takes that station's sideband, or USB if it reports
  none.
- **RADE stations on the waterfall** are marked at the middle of their
  signal, not at the dial. A click still tunes to the dial frequency.
- **RADE receive filter:** it now always fits the signal, also after a
  start. You can still drag it wider for a moment. The next change, such as
  tuning, sets it back.
- The band buttons in RADE go to the calling frequency for your sideband:
  on 40 m 7.174 MHz on USB, 7.177 MHz on LSB.
- **Ctrl+R in the browser** sets the RX mark and no longer reloads the
  page. F5 still does.
- **Squelch slider** in the digital modes: it is greyed out only where it
  does nothing: in PSK with error correction or several carriers, in JS8
  and in WEFAX. Before, a client that connected while the band was quiet
  could not move it until a signal came. Such a client shows the bar beside
  it at once now.
- **First start:** a file that cannot be read in the official program's
  settings is left out and named in the log. Before, one such file meant
  starting with no settings at all. If the copy cannot be written, for
  example on a full disk, the program says so in the terminal and ends.
- **ELAD** radios on a CAT cable: the LSB/USB switch for RADE reaches the
  radio now. Not tested on a real one.
- **Logbook:** a new entry in RADE has the dial frequency now, as FreeDV
  logs it. Before, it was the middle of the signal, and wrong on LSB.
- My own RADE V2 code is replaced by the original's. The TX filter, the
  complete end of a transmission and the station list are still there.
- The second FreeDV Reporter server is gone, with its field in the
  settings. It was only for the V2 beta test. All stations are on
  qso.freedv.org now.
- A digital-mode panel now opens where you left it in that mode, as in the
  original. If you never moved it, it opens two thirds of the way.
- Remote clients and servers must use this build too: protocol 65250.

## dd4ug-1.8.1-4

- No new changes of my own. This build is based on the original's newer
  state after 1.8.1, not on its 1.8.1 release.
- Remote clients and servers must use this build too: protocol 65244.

## dd4ug-1.8.1-3

- **KEEP ZOOM** (FFT → Waterfall box): a mode change keeps the zoom and
  the position of the view, from voice to a digital mode and back. It is
  off by default. FT8, FT4, JS8, WSPR and the other slotted modes still
  zoom to their sub-band.
- **One rule for a click on a signal** in the text modes (PSK, RTTY,
  Olivia, Contestia, THOR, MT63, MFSK, DominoEX, Hell), on the waterfall,
  on a skimmer box and on an RSID box alike:
  - The signal goes under the cursor. If it fits between 300 and 2700 Hz
    in the audio, only the cursor moves.
  - If not, the dial moves as far as needed, to a round 100 Hz. So a
    click far beside the passband, when zoomed out, tunes to the signal.
    Before, the cursor stopped at the edge.
- **Skimmer boxes in the digital modes too:** while you work RTTY, you
  also see the PSK signals and the other RTTY signals next to it. Not in
  FT8, FT4, JS8, WSPR and the other slotted modes.
- **PSK and RTTY skimmer boxes name their mode** at the front, so you see
  at once which mode a signal is.

## dd4ug-1.8.1-2

- **RSID** (fldigi's mode ID), reworked after three code reviews for the
  pull request to the official program:
  - Receiving RSID now needs a wideband IQ source, like the other
    skimmers. It no longer listens to the audio of radios without IQ.
  - Weak bursts are found next to a strong signal too. Before, one strong
    signal anywhere in the window could hide them.
  - A burst's frequency was 2.7 Hz too high; it is now on the signal, as
    in fldigi.
  - Two real stations in mirror places around the window center are both
    shown.
  - A new burst replaces an older box on the same frequency, also of
    another mode.
  - A click on a mode sdroxide does not have tunes there in DIGU, for
    fldigi or another program.
  - A click right after the start, before any digital mode ran, no longer
    resets the digital settings (call, locator, levels) to defaults.
  - In RTTY, a click from a text mode moves the tone pair, as a click on
    the waterfall does.
- **TXID chip in the Hell panel** too.

## dd4ug-1.8.1-1

- **New name:** this build is now called sdroxide-dd4ug (before: the
  `rade-v2` branch). The window title says so.
- **Own settings folder** (`~/.config/sdroxide-dd4ug` on Linux): on the
  first start it is copied from the official program's folder. After that
  the two stay separate, the logbook too.
- **Transmit text** in the keyboard modes and CW, reworked:
  - Type ahead while the station sends. What is sent turns green and stays
    fixed; the rest can still be edited.
  - Only the text up to the caret is sent. Transmit waits at the caret, and
    the held-back text blinks.
  - An RX mark (Ctrl+R or the RX chip) says where to go back to receive.
  - CALL CQ goes back to receive by itself. With SEND ON RETURN, the
    message buttons do too, and a line added while sending goes out in the
    same transmission.
  - Switching TX off stops at once.
- **{DX} and {NAME}** for the message buttons: click a callsign in the
  received text to make it the DX station (and open a log entry);
  right-click any word to take it as the call or the name.
- Based on SDR Oxide 1.8.1. THOR for fldigi, "SSB via DATA", DIGL left of
  DIGU, the SSTV bar and the cleaner PSK and RTTY skimmers were in earlier
  builds of this branch and are now in the official program.
