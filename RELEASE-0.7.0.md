## Web runtime 0.7.0

The document model now recognizes media elements and reports supported media types. Media decoding and playback run in separate Waypoint components.

**Matched versions** · [Waypoint 0.8.0 · Rustium 0.7.0](https://github.com/pramit-maity/waypoint-browser/tree/0.8.0/COMPONENTS.json)

### Install

- **Windows x64** · [Download the per-user installer](https://github.com/pramit-maity/waypoint-runtime/releases/download/0.7.0/waypoint-runtime-0.7.0-Setup-x64.exe). Close the previous version first. Open the installed shortcut or run `waypoint-runtime.exe --self-test` from the installation folder in a terminal. Remove it in Settings → Apps → Installed apps.
- **Debian / Ubuntu amd64** · [Download the Debian package](https://github.com/pramit-maity/waypoint-runtime/releases/download/0.7.0/waypoint-runtime-0.7.0-amd64.deb), run `sudo apt install ./waypoint-runtime-0.7.0-amd64.deb` in the download folder, then run `waypoint-runtime --self-test`.
- **Portable** · Extract the Windows ZIP or Linux tar.xz and keep the files together. The [source ZIP](https://github.com/pramit-maity/waypoint-runtime/releases/download/0.7.0/waypoint-runtime-0.7.0-source.zip) and SHA256SUMS.txt are attached below.

### Limits

DOM and security policy support remain partial. Web API support is incomplete and the worker isolation is experimental.

Development preview for public test data. The Windows binaries are unsigned. Avoid private accounts and sensitive data. Review the [source and license](https://github.com/pramit-maity/waypoint-runtime/tree/0.7.0) before using or distributing the code.
