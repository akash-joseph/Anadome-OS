# Anadome OS

A light desktop operating system with its own boot screen, desktop, file manager and web browser. Built on the Linux kernel and a minimal Debian 13, with the desktop written in Rust.

## Screens

These are the design screens Anadome is built from, not captures of the running system. Some details differ in the current build.

| Boot screen | Desktop |
|---|---|
| ![Boot screen](design/screens/boot.png) | ![Desktop](design/screens/desktop.png) |
| **Files** | **App launcher** |
| ![Anadome Files](design/screens/files.png) | ![App launcher](design/screens/launcher.png) |

## Why I made this

My Mac's display stopped working. I have AppleCare+, and I had a scheduled appointment at an Apple service center to get my Mac checked. I rode my scooter there for that appointment, around two hours away. It was the worst customer service I have ever had. Before even asking what was wrong, they told me they would not check or repair it, and asked me to come another day. When I said I had AppleCare+, they told me they didn't care. So why was I given a scheduled appointment at all?

They were very rude. They behaved as if they owned something so big that I was someone they could simply ignore.

Anadome is my answer. It may not be as good as what they make, and it is certainly not the best. It is a statement: it doesn't matter how big you are. If I, or anyone, wants to build something, we will build it.

The first version was made in just 24 hours.

## What's in it

- Its own boot screen
- A top bar, dock, app launcher and date widget
- **Anadome Files**, a file manager
- **Anadome Web**, a browser window built on the WebKit engine, with Firefox included as well
- Notes, photos, music, terminal and settings, using existing open-source apps

## Status

This is an early test version. Expect bugs. It runs from a USB stick and **has no hard disk installer yet**. Changes you make are lost when you shut down. Don't rely on it for anything important.

## Try it

1. Download `anadome.iso` from [Releases](../../releases).
2. Write it to a USB stick with a tool such as Rufus or balenaEtcher. **This erases the stick.**
3. Restart your computer and choose the stick from the boot menu.

It is for 64-bit Intel and AMD PCs. It will not run on Apple silicon Macs.

## Build it yourself

Fork this repository, then open Actions, choose "Build Anadome ISO" and run the workflow. The finished ISO appears under your fork's Releases.

| Path | Contents |
|---|---|
| `iso/shell` | Desktop, file manager and browser (Rust) |
| `iso/plymouth`, `iso/art` | Boot screen |
| `iso/files` | Session, window theme and settings |
| `iso/icons` | App icons |
| `design` | Screen designs and brand colors |

`install.sh` and `desktop/` belong to an earlier Xubuntu version and are not part of the ISO.

## Contributing

Ideas, bug reports and pull requests are welcome. Good places to start: a hard disk installer, copy and move in Anadome Files, and history in Anadome Web.

## Credits and license

Anadome's own code and artwork are released under the [MIT License](LICENSE). The ISO also contains Debian packages and firmware, which keep their own licenses. Their sources are available from [Debian](https://www.debian.org/distrib/packages).

Anadome is an independent project. It is not affiliated with or endorsed by Apple or Debian.
