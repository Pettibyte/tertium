---
title: Tertium UI
nav_order: 1
---

# Tertium UI

Tertium is a write-once, run-anywhere UI framework. It pairs [A2UI](https://www.a2ui.org) declarative screens with Rust code-behind, compiles to WebAssembly on the web, and drives native controls on native targets.

Start with [Getting started](getting-started.md). For the ideas behind the framework, read the [Manifesto](Manifesto.md).

## See the weather sample run

The [Weather sample](https://github.com/Pettibyte/tertium/blob/main/samples/weather/README.md) is the reference application: one Rust app and shared A2UI screens, captured on each target.

### Web

<img src="screenshots/ny-web.png" alt="The web app" width="520" style="max-width: 100%; height: auto;">

### iOS

<img src="screenshots/seattle-ios.png" alt="The iOS app" width="320" style="max-width: 100%; height: auto;">

### macOS

<img src="screenshots/chicago-macos.png" alt="The macOS app, rendering a live NWS report" width="520" style="max-width: 100%; height: auto;">

The macOS Add sheet presents the native sheet with its header title and single dismiss target:

<img src="screenshots/add-sheet-macos.png" alt="The macOS Add sheet" width="520" style="max-width: 100%; height: auto;">

### Windows - WinUI 3

<img src="screenshots/seattle-windows.png" alt="The Windows app" width="520" style="max-width: 100%; height: auto;">
