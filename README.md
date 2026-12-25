# Anadome 0.1

A light, fast desktop OS with its own boot screen and desktop, built on the Linux kernel and a minimal Debian 13. A student project.

## Build the ISO

Actions tab, "Build Anadome ISO", Run workflow. The finished `anadome.iso` appears under Releases.

## What is where

| Path | Contents |
|---|---|
| `iso/shell` | Menu bar, dock, launcher and widgets (Rust) |
| `iso/plymouth`, `iso/art` | Boot screen |
| `iso/files` | Session, window theme and settings |
| `iso/icons` | App icons |
| `design` | Screen designs and brand colors |

`install.sh` and `desktop/` belong to the earlier Xubuntu version and are not part of the ISO.

## Status

Test version. It runs from a USB stick and has no hard disk installer yet.
