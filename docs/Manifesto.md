---
title: "Manifesto"
nav_order: 170
---

# The Third Way: Write Once, Run Everywhere

## The Current Choices

Cross-platform UI development has always demanded a compromise.

**Paradigm A: Own the pixels.** Frameworks like Flutter, Slint, and Compose Multiplatform bring their own rendering engines to every platform. The reward is consistency: one layout engine, one design system, one UI that looks and behaves nearly identically everywhere. But this consistency comes at a cost. On the web, the DOM disappears behind a canvas. Native controls become imitations. Accessibility, text selection, browser integration, and platform conventions must be painstakingly recreated.

**Paradigm B: Embrace the platform.** React Native and similar frameworks translate shared UI abstractions into native controls. The result feels more at home on each device, but introduces another compromise: the web becomes a secondary target. CSS is incomplete, layout semantics diverge, and developers navigate platform-specific components, styling systems, and compatibility layers.

Neither paradigm delivers the complete promise of **write once, run everywhere**.

What's missing is a framework that treats the web as a first-class web platform, native operating systems as first-class native platforms, and the developer's source code as truly universal.

## The Vision

We believe developers should write an application once and run it with the natural UI of each supported platform.

**Real DOM on the web. Real native controls on Android, iOS, and macOS. One component model, one Rust app.**

The foundation is [A2UI](https://a2ui.org/), an existing standard for describing interfaces in JSON.

A2UI provides a shared vocabulary for interface semantics: buttons, inputs, text, images, containers, and actions. Each platform renders the same description with its own controls.

A2UI also provides [platform-specific renderers](https://a2ui.org/concepts/sdks/#renderer-sdk) for web (React, Angular, Lit), Flutter, SwiftUI, and Jetpack Compose.

Layout uses the A2UI Basic Catalog unchanged, providing a robust set of controls, and we augment with app framework concepts for navigation, deep links, hamburger-menu drawers, and narrowly-scoped layout additions.
 
For behavior, Rust controllers handle typed actions and update the data that screens bind to.

On the web, Rust compiles to WebAssembly and the A2UI renderer uses the real DOM. On Android, iOS, and macOS, Rust compiles to native code and A2UI renderers use platform controls.

No JavaScript runtime on native. No WebViews masquerading as native apps. No canvas masquerading as the web.

## The Plan

We will build three layers:

1. **A build tool** that checks and bundles A2UI screens and builds their Rust controllers for each target.

2. **A shared session runtime** that connects Rust state and actions to upstream A2UI renderers, with dedicated hosts for the browser, Android, and iOS.

3. **A portable component ecosystem** that starts with the A2UI Basic Catalog, shares app-wide theme tokens, and supports custom controls with one renderer per platform.

We will begin small: buttons, text, inputs, basic layouts, and typed actions. We will prove the architecture with sample weather app that validates the code, makes real API calls, and exercises all framework functionality.

## The Third Way

Pixel-perfect consistency should not require abandoning the DOM. Native performance should not require abandoning web ergonomics. Cross-platform development should not mean accepting the lowest common denominator.

We can preserve the strengths of each platform without fragmenting the developer experience.

**One source. One declarative UI model. Real web. Real native.**

We don't have to choose between the two paradigms anymore. That's why we call it Tertium: Latin for "the third one."

**We can have it all.**