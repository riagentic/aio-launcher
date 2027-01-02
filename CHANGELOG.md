# Changelog

## [0.4.14] - 2027-01-02

- Arch Linux: installing tools works on a fresh system whose package list was never fetched.

## [0.4.13] - 2027-01-02

Rebuilt on aio-rs. Version 0.3 updates itself into this one: your app list, settings and installed apps come along.

- Ready-made builds: an app whose GitHub release has one for your system installs in seconds, with no build tools. Its … menu, or Settings for all, builds from source instead.
- The Linux download is under 5 MB, before 33 MB; Windows under 4 MB, before 25 MB.
- Five more apps: aipro, Capture, guard, ricon and Skyhawk.
- Terminal apps: built with cargo, opened in your terminal.
- A build shows its time and its newest line of output, and can be cancelled.
- An update cut short (cancelled, or the computer went down) goes back to the version you had.
- Filters: all, installed, updates. `/` searches. The layout and the order are remembered.
- Settings: the build cache's size and a button to clean it, start with the computer, removed apps come back with a click.
- Its own updates are signed.
- An empty install folder of your own is no longer refused after the first look for updates.
- aio-rs apps are built by a copy of `ax` the launcher keeps for itself.
