# Changes in sdroxide-dd4ug

Only the changes of this build. Each release also has everything of the
official SDR Oxide version it is based on; its release notes are linked in
each release. Newest first. The release workflow puts the section of the
tag into the release text.

## dd4ug-1.8.1-4

- **Up to date with the original's development** after 1.8.1 (protocol
  244). These changes are not in its 1.8.1 release notes yet:
  - **RSID** and the PSK skimmer windows above the dial are now part of
    the original program. They came from this build.
  - FT8/FT4: **Hold while DX is busy** (FT8/FT4 setup). It is on by
    default. Switched off, you keep calling a DX station that is working
    someone else.
  - A satellite lock is kept across a restart.
  - TCI: CW goes to the rig's own keyer.
  - PlutoSDR: a transmitter switch, and the speakers can be muted while
    transmitting. Icom LAN: power off keeps the network session.
  - rigctld: a radio picker on the Servers page, and more commands that
    Hamlib clients send.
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
