# Logo

A message sits on a pier. That is the name of the app and what it does: texts
from a phone arrive at a fixed place on a PC and wait there.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="images/logo/parts-dark.png">
    <img src="images/logo/parts-light.png" alt="The TextPier logo with its four parts labeled: the message, the night, the pier and the water" width="720">
  </picture>
</p>

## What each part means

- **The message** is the brightest shape, because it's the reason to open the
  app. Its two lines read as text without spelling anything.
- **The pier** holds the message. TextPier gives Messages its own place, so a
  text doesn't get lost among browser tabs.
- **The water** separates the phone from the PC. It also shows that the shape
  above it is a pier. Without water, it looked like a bench.
- **The night** is the dark blue behind them, and it matches the Settings window. The
  sand color looks like a lamp left on.

## Why it changed

The first logo was a placeholder from the week I started the app. Its idea
was right, so the new one keeps it. The drawing had three problems:

- The bubble and pier filled about 60% of the icon's width, so both looked small on the taskbar.
- The lines and the pier blurred at 16 px, the size of a title bar icon.
- The dark teal disappeared against a dark title bar.

## Ideas I set aside

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="images/logo/ideas-dark.png">
    <img src="images/logo/ideas-light.png" alt="The previous logo and four ideas: a T-shaped pier, planks as lines of text, a pale pier and two speech bubbles" width="720">
  </picture>
</p>

Real piers often end in a crossbar, which makes a T from above. I drew that T
inside a speech bubble, and it turned a picture anyone can read into a letter
that needs explaining. An early version also looked like a helmet. Going back
to the message on a pier fixed both.

## Small sizes

Windows shows the logo at 16 to 32 px most of the time, so those sizes have
their own drawing. It drops the soft edges and lines up the text and the pier
with whole pixels.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="images/logo/small-dark.png">
    <img src="images/logo/small-light.png" alt="Enlarged 16 pixel icons: the previous logo, the large drawing shrunk, the small drawing and the two tray icons" width="720">
  </picture>
</p>

The tray icon uses one color and leaves out the water. It is sand on a dark
taskbar and navy on a light one, with room for the red unread dot.

## Colors

| Part | Color |
| --- | --- |
| Message | `#FFE3BD` to `#FFC27A` |
| Pier | `#FFC98A` |
| Night | `#34569C` to `#141D33` |
| Water | `#3F86C9` to `#24588F` |
| Text lines | `#1D2F5A` |

## Files

| File | Use |
| --- | --- |
| [icon.svg](../assets/icon.svg) | 48 px and larger |
| [icon-small.svg](../assets/icon-small.svg) | 16 to 32 px |
| [icon.png](../src-tauri/icons/icon.png) | 512 px picture with a transparent background |
| [tray-light.svg](../assets/tray-light.svg) | One color, for light backgrounds |
| [tray-dark.svg](../assets/tray-dark.svg) | One color, for dark backgrounds |

Use these files when you write about TextPier. Please don't use them for
another app or in a way that suggests Google made or endorses TextPier.
[Development](DEVELOPMENT.md#logo-and-icons) explains how to rebuild the icons.
