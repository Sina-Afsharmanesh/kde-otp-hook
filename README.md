# kde-otp-hook

Event-driven KDE Connect OTP extractor for Wayland. It listens for incoming SMS
notifications from KDE Connect, extracts OTPs of the form `code:123456`, copies
the digits to the clipboard, and shows a desktop notification.

## Features

- Event-based: subscribes to KDE Connect D-Bus signals, no polling.
- SMS inbox only: ignores non-inbox messages.
- OTP parser: matches `code`, optional spaces and `:`/`-`, then digits.
- Clipboard: writes the digits only (no trailing newline).
- Notifications: uses `org.freedesktop.Notifications` directly.
- Systemd user service with auto-start for `kdeconnectd` and `kdeconnect-sms`.

## How it works

The binary listens on the session bus for:

- Interface: `org.kde.kdeconnect.device.conversations`
- Member: `conversationUpdated`
- Path: `/modules/kdeconnect/devices/<DEVICE_ID>`

It parses the structured D-Bus payload, checks the message box (inbox only),
extracts the SMS text and sender info, then searches for the first OTP that
matches the `code` pattern.

## Requirements

- KDE Connect installed and paired.
- KDE Connect SMS plugin enabled.
- Wayland compositor with `ext-data-control` or `wlr-data-control` support
  (needed for clipboard access via `wl-clipboard-rs`).
- systemd user session (for the provided user service).

## Install (Arch / PKGBUILD)

From the repo root:

```sh
makepkg -si
```

This installs:

- `/usr/bin/kde-otp-hook`
- `/usr/lib/systemd/user/kde-otp-hook@.service`
- `/usr/share/kde-otp-hook/kde-otp-hook.env` (template env file)

## Install (manual)

```sh
cargo build --release
install -Dm755 target/release/kde-otp-hook /usr/bin/kde-otp-hook
install -Dm644 kde-otp-hook@.service /usr/lib/systemd/user/kde-otp-hook@.service
install -Dm644 kde-otp-hook.env /usr/share/kde-otp-hook/kde-otp-hook.env
```

## Configuration

Create an environment file per instance:

```sh
mkdir -p ~/.config/kde-otp-hook
cp /usr/share/kde-otp-hook/kde-otp-hook.env ~/.config/kde-otp-hook/phone.env
```

Edit `~/.config/kde-otp-hook/phone.env` and set:

```
DEVICE_ID=your_device_id
```

## Find your DEVICE_ID

Option 1 (KDE Connect CLI):

```sh
kdeconnect-cli -l
```

Option 2 (D-Bus):

```sh
gdbus introspect --session --dest org.kde.kdeconnect \
  --object-path /modules/kdeconnect/devices | rg -o "node [0-9a-f]+"
```

Use the hex ID shown in the device path.

## Enable the service

```sh
systemctl --user daemon-reload
systemctl --user enable --now kde-otp-hook@phone
```

You can run multiple instances (one per device):

```sh
systemctl --user enable --now kde-otp-hook@work
systemctl --user enable --now kde-otp-hook@personal
```

Each instance uses `~/.config/kde-otp-hook/<instance>.env`.

## Run without systemd

```sh
kde-otp-hook <DEVICE_ID>
```

## Notes and behavior

- Only messages in the inbox are processed.
- The first match is used; digits are copied as-is.
- The service prints `OTP copied: ...` to stdout; in systemd this goes to the
  user journal. If you consider OTPs sensitive, rotate or restrict logs.

## Troubleshooting

Check service status and logs:

```sh
systemctl --user status kde-otp-hook@phone
journalctl --user -u kde-otp-hook@phone -xe
```

Common issues:

- Missing env file: ensure `~/.config/kde-otp-hook/<instance>.env` exists.
- Clipboard failures: compositor may not support data-control protocols.
- No OTPs copied: verify SMS format contains `code` followed by digits.

## Development

```sh
cargo run -- <DEVICE_ID>
```

Profiles are tuned for fast dev builds and optimized releases (see
`Cargo.toml`).

## License

No license file is included yet. Add a LICENSE file if you plan to distribute
this publicly.
