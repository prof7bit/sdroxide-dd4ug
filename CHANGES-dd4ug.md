# Changes in sdroxide-dd4ug

Only the changes of this build. Each release also has everything of the
official SDR Oxide version it is based on; its release notes are linked in
each release. Newest first. The release workflow puts the section of the
tag into the release text.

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
