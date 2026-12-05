
## Downloads

| File | System |
|---|---|
| `…-windows-x86_64.zip` | Windows 10/11 (64 bit) |
| `…-macos-arm64.tar.gz` | macOS on Apple silicon (M1 and later) |
| `…-macos-x86_64.tar.gz` | macOS on Intel |
| `…-linux-x86_64.tar.gz` | Linux x86_64 (glibc 2.35 or newer) |

Unpack and start `picture-frame-generator` (Windows: `picture-frame-generator.exe`) – without arguments it opens the graphical user interface; `picture-frame-generator --help` shows the command line options.

The binaries are not signed. On macOS, remove the quarantine flag once after unpacking: `xattr -d com.apple.quarantine picture-frame-generator`. On Windows, SmartScreen may ask for confirmation ("More info" → "Run anyway").
