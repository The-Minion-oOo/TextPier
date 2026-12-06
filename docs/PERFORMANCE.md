# Memory use

The [release workflow](../.github/workflows/release.yml) measures TextPier and
Microsoft Edge in app mode on the same GitHub Windows runner. Both load the
signed-out Google Messages for Web pairing page with fresh profiles.

Each reading is the median of ten samples taken three seconds apart after
the page loads and settles for 60 seconds. TextPier's reading includes the
app and its WebView2 descendants. Edge's includes its app process and Edge
descendants from the temporary profile. The TextPier tray reading follows a
further 60 seconds in the tray. Edge's background reading in the data file
uses a minimized window. Launch time is the median of three launches with
new profiles. MB means 1,000,000 bytes.

<!-- memory-table:start -->

| Version | Architecture | TextPier (MB) | In tray (MB) | Processes | Launch (s) | Setup (MB) | Edge app (MB) | My PC, phone paired (MB) |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | --- |

<!-- memory-table:end -->

![TextPier memory use by release on x64 and ARM64 Windows runners](performance/memory.svg)

The [data file](performance/memory.json) includes the runner image, Windows
build, engine versions, installed size, and separate app and child process
readings. The hosted runners differ from a real PC. A signed-out page uses
less memory than a paired account with conversations open. Numbers vary by
WebView2 version, and the Edge comparison applies to the same run.

## Measure your running apps

1. Open TextPier and the Messages app installed from Edge. Close other
   Edge windows if you want an Edge reading.
2. Run `pwsh -File tools/measure-memory.ps1 -Running` from the repository
   root. Share the `TextPier` and `Edge app` totals if both appear.

**About TextPier → Details → Memory in use** shows a single reading when the
window opens. **Copy details** includes that value. Older Windows builds may
show **Unavailable**. My paired readings appear in a separate column when I
have them.
