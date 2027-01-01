# Memory use

The [memory workflow](../.github/workflows/memory.yml) measures TextPier and
Microsoft Edge in app mode on x64 and ARM64 Windows runners. Both open the
signed-out Google Messages for Web pairing page with fresh profiles.
Automatic update checks are off so an older version can run without an
update dialog.

The script waits 45 seconds, then checks for a renderer and three consecutive
private working set samples within 2%. After another 60 seconds, it takes ten
samples three seconds apart and keeps the median. On clean installs, the
workflow flags movement above 2% between the medians of the first three,
middle four and last three readings. It keeps the original ten readings
in the calculation even when memory changes during the run.

TextPier's total includes the app and its WebView2 descendants.
Edge's includes the app process and its
Edge descendants. For the second reading, TextPier starts in the tray with a
fresh profile. Edge stays minimized for 60 seconds. Each workflow run keeps
the middle TextPier result from three trials and the Edge result from that
same trial. The v0.5.4 ARM64 row uses the median of two follow-up workflow
runs. The v0.5.5 rows use medians from three workflow runs per
architecture. The v0.5.6 rows also use three runs per architecture. I ran v0.5.5 on the same day for comparison.
The v0.5.7 to v0.6.1 rows use three runs per architecture, each with the
previous release measured again on the same day. For the v0.6.1 comparison,
the new v0.6.0 measurements were 91.9 MB open and 91.7 MB in the tray on x64,
and 83.1 MB open and 87.4 MB in the tray on ARM64. The table keeps each
release's original readings. MB means 1,000,000 bytes.

On ARM64, the initial v0.6.1 medians rose 30.3% open and 24.1% in the
tray. Both exceeded the 15% limit. On three machines running both releases
in both orders, the [first comparison](https://github.com/The-Minion-oOo/TextPier/actions/runs/53182023291)
showed increases of 27.4% open and 14.3% in the tray.
The [repeat](https://github.com/The-Minion-oOo/TextPier/actions/runs/53207457138)
measured 100.4 to 102.1 MB open (+1.7%) and 98.05 to 87.25 MB in the tray
(−11.0%). Both comparisons used the same published installers.

A [separate check](https://github.com/The-Minion-oOo/TextPier/actions/runs/53207459668)
on four machines found that WebView2's resident memory changed during
sampling. The gap between releases fell from 13.1% to 2.6% after 90 seconds.
Private bytes differed by less than 1% at both readings. These short runs
don't establish how much memory a paired session will use over time.

<!-- memory-table:start -->

| Version | Architecture | Runner image | TextPier (MB) | In tray (MB) | Processes | Setup (MB) | Installed (MB) | Edge app (MB) |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| v0.6.1 | x64 | win25-vs2026 | 95.1 | 91.2 | 8 | 4.22 | 17.11 | 102.8 |
| v0.6.1 | arm64 | win11-vs2026-arm64 | 108.3 | 108.5 | 8 | 3.83 | 14.71 | 124.7 |
| v0.6.0 | x64 | win25-vs2026 | 96.4 | 92 | 8 | 4.22 | 17.04 | 100.2 |
| v0.6.0 | arm64 | win11-vs2026-arm64 | 88.4 | 82.4 | 8 | 3.81 | 14.6 | 129.1 |
| v0.5.9 | x64 | win25-vs2026 | 95.9 | 89.8 | 8 | 4.15 | 16.96 | 119.8 |
| v0.5.9 | arm64 | win11-vs2026-arm64 | 96.1 | 81.9 | 8 | 3.74 | 14.52 | 73.8 |
| v0.5.8 | x64 | win25-vs2026 | 94.8 | 88.2 | 8 | 4.14 | 17 | 107.8 |
| v0.5.8 | arm64 | win11-vs2026-arm64 | 82.4 | 79.7 | 8 | 3.69 | 14.48 | 99.6 |
| v0.5.7 | x64 | win25-vs2026 | 96.4 | 89.5 | 8 | 4.14 | 17 | 109.9 |
| v0.5.7 | arm64 | win11-vs2026-arm64 | 85.2 | 83.5 | 8 | 3.69 | 14.48 | 94.9 |
| v0.5.6 | x64 | win25-vs2026 | 97.3 | 97.4 | 8 | 4.12 | 16.9 | 111.6 |
| v0.5.6 | arm64 | win11-vs2026-arm64 | 84.1 | 84.3 | 8 | 3.68 | 14.44 | 106.5 |
| v0.5.5 | x64 | win25-vs2026 | 94 | 91 | 8 | 4.05 | 16.8 | 109.5 |
| v0.5.5 | arm64 | win11-vs2026-arm64 | 82.3 | 84.9 | 8 | 3.61 | 14.29 | 98 |
| v0.5.4 | x64 | win25-vs2026 | 90.7 | 90 | 8 | 4.04 | 16.79 | 108.4 |
| v0.5.4 | arm64 | win11-vs2026-arm64 | 96 | 93.3 | 8 | 3.6 | 14.26 | 118.1 |
| v0.5.3 | x64 | win25-vs2026 | 91.5 | 89.8 | 8 | 4.04 | 16.78 | 107 |
| v0.5.3 | arm64 | win11-vs2026-arm64 | 85.6 | 80.9 | 8 | 3.6 | 14.25 | 83.9 |
| v0.5.2 | x64 | win25-vs2026 | 89.2 | 87.1 | 8 | 4.04 | 16.77 | 103 |
| v0.5.2 | arm64 | win11-vs2026-arm64 | 81.5 | 79.5 | 8 | 3.59 | 14.24 | 101.8 |
| v0.5.1 | x64 | win25-vs2026 | 100.6 | 88.9 | 8 | 4.03 | 16.69 | 109.7 |
| v0.5.1 | arm64 | win11-vs2026-arm64 | 80.5 | 81.9 | 8 | 3.59 | 14.18 | 103.2 |
| v0.5.0 | x64 | win25-vs2026 | 91.6 | 88.7 | 8 | 4.03 | 16.73 | 104.9 |
| v0.5.0 | arm64 | win11-vs2026-arm64 | 83.2 | 84.9 | 8 | 3.58 | 14.17 | 99.8 |
| v0.4.0 | x64 | win25-vs2026 | 98 | 91.6 | 8 | 3.98 | 16.55 | 105.3 |
| v0.4.0 | arm64 | win11-vs2026-arm64 | 83.8 | 78.3 | 8 | 3.55 | 14.05 | 120.2 |
| v0.3.5 | x64 | win25-vs2026 | 90.6 | 97.1 | 8 | 3.95 | 16.39 | 104.7 |
| v0.3.4 | x64 | win25-vs2026 | 92 | 87.9 | 8 | 3.88 | 16.22 | 103.3 |

### My PC, phone paired

- v0.6.0 (x64) used 80.7 to 207 MB in TextPier across readings. With both apps showing the same account in one session, TextPier used 122 MB (8 processes). The Edge app used 630 MB excluding extension processes and 724 MB including them (15 processes total). Both Edge figures include its shared background processes.
- v0.5.9 (x64) used 124.3 MB in TextPier.
- v0.5.4 (x64) used 106.9 MB in TextPier.
- v0.5.3 (x64) used 225.9 MB in TextPier.
- v0.5.1 (x64) used 187.9 MB in TextPier.
- v0.5.0 (x64) used 308 to 369 MB in TextPier across readings. With both apps showing the same account in one session, TextPier used 369 MB (14 processes). The Edge app used 767 MB excluding extension processes and 1258 MB including them (18 processes total). Both Edge figures include its shared background processes.

<!-- memory-table:end -->

![TextPier memory use by release on Windows runners](performance/memory.svg)

The [data file](performance/memory.json) includes engine versions, installed
size, and separate app and child process readings. The runners are virtual
machines. The paired readings come from one x64 PC. Real use depends on
conversations, photos, how long TextPier has run and the WebView2 version.
Minimizing the window can lower it too. On my PC, v0.6.0 used about 205 MB
when left open, and about 120 MB after I minimized and reopened it. For the
v0.6.0 comparison, I did the same with both apps. The v0.5.9 reading also
followed a minimized window. Across the v0.6.0 readings, the Edge app used 630
to 654 MB without its extensions and 724 to 1396 MB with them.
Repeated ARM64 runner measurements of the same builds varied by more than
20%, so a single ARM64 difference between releases needs more measurements
to confirm.

## Measure a clean installation

Run the [memory workflow](../.github/workflows/memory.yml) with the published
release tag. It verifies the installer checksum and measures the setup on a
disposable Windows runner. ARM64 readings start with v0.4.0.

## Measure your running apps

1. Open TextPier and the Messages app installed from Edge. Close other
   Edge windows if you want an Edge reading.
2. Run `pwsh -File tools/measure-memory.ps1 -Running` from the repository
   root. Add `-Output <record-file>` to save the measurements locally.

**About TextPier → Details → Memory in use** updates in the background when
you open About or return to it. **Copy details** takes a fresh reading and
includes it in the copy. Older Windows builds may show **Unavailable**.
