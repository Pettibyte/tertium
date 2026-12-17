---
title: "Web frameworks"
nav_order: 160
---

# Web frameworks

The Tertium Web host renders A2UI screens with a renderer of your choice: React, Angular, or Lit. The `ttm` CLI scaffolds a project for the framework that you select. Your screens, page controllers, and `tertium.json` manifest stay the same in all three projects.

> This guide describes planned features. The package names are drafts. The current Web workflow uses React only. See [Getting started](getting-started.md) for the draft developer experience.

## How the Web host is layered

The Web host splits into three packages. Each package has one job.

| Package | Registry | Responsibility |
| --- | --- | --- |
| `tertium-web-bridge` | crates.io | Binds the Tertium session to WebAssembly. Contains no UI code. |
| `@tertium/web` | npm | The shared host shell: session glue, host requests, theme, and history. |
| `@tertium/controls-react` | npm | React implementations of the controls in `tertium-controls`. |

The Rust bridge never changes with the framework. It exposes the same session API to every renderer. The framework choice changes only the view layer: which renderer mounts the screens and which package provides the control implementations.

Tertium builds on the upstream A2UI renderers. A2UI provides React, Lit, and Angular renderers on one shared core, `@a2ui/web_core`. The Tertium packages add the session binding, the host shell, and the control implementations.

## Create a project

Run `ttm new` with the `--framework` flag:

```console
$ ttm new my-app --framework react
Created my-app/
```

The flag accepts `react`, `angular`, or `lit`. The default is `react`.

The generated project depends on the published packages. This example shows the React project:

```json
{
  "dependencies": {
    "@tertium/web": "^0.1",
    "@tertium/controls-react": "^0.1"
  }
}
```

The generated Web project contains the mount entry point, the Vite configuration, and the theme stylesheet. You do not edit the host shell. The shell arrives as a versioned package, so a package update gives your app the host fixes.

## Compare the frameworks

All three frameworks render the same A2UI screens from the same session. The differences are the renderer package and the control implementations.

| Framework | Upstream renderer | Tertium controls | Status |
| --- | --- | --- | --- |
| React | `@a2ui/react` | `@tertium/controls-react` | Available first |
| Angular | `@a2ui/angular` | `@tertium/controls-angular` | Planned |
| Lit | `@a2ui/lit` | `@tertium/controls-lit` | Planned |

Custom controls follow the same pattern. You declare the control contract once in Rust with `tertium-controls`. Then you provide one implementation package per framework. See [Custom controls](custom-controls.md).

## Change the framework later

Each project uses one framework. The framework choice does not touch your app logic.

1. Create a new project with the framework that you want.
2. Copy the `app/` directory and `tertium.json` from the old project.
3. Run `ttm check`. The screens and controllers pass the same checks.

Your page controllers are framework-independent. They produce the typed contracts that every renderer consumes. A screen that renders in React renders in Angular and Lit without changes.

## The native hosts

The iOS host follows the same layering. The `tertium-ios-bridge` crate on crates.io binds the session. The Swift shell ships as a SwiftPM package. The control implementations ship inside that package. See [Build and deploy](build-and-deploy.md) for the native build workflow.
