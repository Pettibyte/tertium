/** Apply ordered local session batches to browser history and the upstream React renderer. */
import { A2uiSurface, type ReactCatalogComponent } from '@a2ui/react';
import { batchWrite, MessageProcessor, type ActionPayload, type Catalog, type SurfaceModel } from '@a2ui/web_core';
import { flushSync } from 'react-dom';
import { createRoot, type Root } from 'react-dom/client';
import { startRequest, type HostRequest, type Outcome } from '../requests.ts';
import { mountShell, type DrawerLabels, type HistoryMode, type ShellOptions } from './shell.ts';
import { builtInCatalogs, sessionCatalogs } from './catalogs.ts';
import { mountTheme, type ThemeOptions } from './theme.ts';

const MAX_QUEUED_EVENTS = 256;
type Mount =
  | { state: 'page'; pageInstanceId: number; pattern: string; surfaceId: string }
  | { state: 'notFound' | 'forbidden' };
type Batch = {
  sessionId: number;
  sequence: number;
  history?: { path: string; mode: HistoryMode };
  mount?: Mount;
  messages: unknown[];
  requests: HostRequest[];
  languageTag?: string;
  themeMode?: ThemeOptions['mode'];
  drawerLabels?: DrawerLabels;
};
type Event =
  | ({ kind: 'action'; pageInstanceId: number } & Pick<ActionPayload, 'name' | 'surfaceId' | 'sourceComponentId' | 'context'>)
  | { kind: 'attached'; pageInstanceId: number }
  | { kind: 'lifecycle'; foreground: boolean }
  | { kind: 'result'; sessionId: number; pageInstanceId: number; requestId: number; requestKind: HostRequest['kind']; outcome: Outcome }
  | { kind: 'wake' }
  | { kind: 'startup'; path: string | null; foreground: boolean }
  | { kind: 'navigate'; path: string; mode: HistoryMode };

/** WASM returns undefined only for rejected input. Fatal bridge errors throw. */
export type AppSession = {
  session_id(): number;
  dispatch_event_json(event: string): string | undefined;
  close(): void;
  free(): void;
};

/** Callable cleanup with controls for the live view and browser navigation. */
export type MountedApp = (() => void) & {
  /** Reattach the same live renderer without another load. */
  attach(): void;
  /** Unmount the view, keeping the session, model and pending requests. */
  detach(): void;
  /** Open a local URL. Pass `replace` to reuse the current history entry. */
  navigate(url: string, replace?: boolean): void;
};

/** Session identities and sequence numbers are positive u32 values. */
function validId(value: number): boolean {
  return Number.isInteger(value) && value > 0 && value <= 0xffffffff;
}

/** Runtime catalogs and theme settings from the generated Web entry point. */
export type WebOptions = { catalogs?: Catalog<ReactCatalogComponent>[]; theme?: ThemeOptions };

/** Open one generated app. Only preview may substitute a checked document by route pattern. */
export function mountApp(
  container: HTMLElement,
  open: (wake: () => void) => AppSession,
  screens: Readonly<Record<string, string>> | undefined,
  namespace: string | undefined,
  shellOptions: ShellOptions,
  { catalogs = builtInCatalogs, theme }: WebOptions = {},
): MountedApp {
  const document = container.ownerDocument;
  const renderer = sessionCatalogs(catalogs);
  let shell: ReturnType<typeof mountShell>;
  let unmountTheme: (() => void) | undefined;
  let session: AppSession | undefined;
  let sessionId: number;
  let sequence = 0;
  let processor: MessageProcessor<ReactCatalogComponent> | undefined;
  let surface: SurfaceModel<ReactCatalogComponent> | undefined;
  let root: Root | undefined;
  // Page zero owns startup requests before Rust commits the first route.
  let pageInstanceId = 0;
  let attached = false;
  let viewAttached = true;
  let language: string | undefined;
  let foreground = document.visibilityState === 'visible';
  let closed = false;
  let draining = false;
  const queue: Event[] = [];
  const pending = new Map<number, { cancel: () => void }>();

  function handOff(request: HostRequest) {
    // Entry identity prevents a late completion after page replacement.
    const id = request.requestId;
    if (!validId(id) || pending.has(id) || request.pageInstanceId !== pageInstanceId) {
      throw new Error('Invalid Tertium request');
    }
    const entry = { cancel: () => {} };
    pending.set(id, entry);
    function complete(outcome: Outcome) {
      // Never dispatch inline, even if an adapter fails synchronously.
      if (closed || pending.get(id) !== entry) return;
      pending.delete(id);
      enqueue({ kind: 'result', sessionId, pageInstanceId, requestId: id, requestKind: request.kind, outcome });
    }
    try {
      entry.cancel = startRequest(document, namespace, request, complete);
    } catch {
      complete({ kind: 'error', code: 'unavailable' });
    }
  }

  function install(mount: Mount, messages: unknown[]) {
    // The new route supersedes all pending work and the old renderer.
    clearPage();
    if (mount.state !== 'page') {
      if (mount.state !== 'forbidden' && mount.state !== 'notFound') throw new Error('Invalid route state');
      return;
    }
    const page = mount.pageInstanceId;
    if (!validId(page)) throw new Error('Invalid Tertium page');
    pageInstanceId = page;
    processor = new MessageProcessor<ReactCatalogComponent>(renderer.catalogs, (action) => {
      const { name, surfaceId, sourceComponentId, context } = action;
      enqueue({ kind: 'action', pageInstanceId: page, name, surfaceId, sourceComponentId, context });
    });
    if (screens && Object.hasOwn(screens, mount.pattern)) messages[0] = JSON.parse(screens[mount.pattern]);
  }

  function dispatch(event: Event) {
    // A navigation can supersede queued actions and adapter completions.
    if ('pageInstanceId' in event && event.pageInstanceId !== pageInstanceId) return;
    const response = session!.dispatch_event_json(JSON.stringify(event));
    if (response === undefined) return;
    const batch: Batch = JSON.parse(response);
    if (batch.sessionId !== sessionId || !validId(batch.sequence) || batch.sequence !== sequence + 1 ||
        !Array.isArray(batch.messages) || !Array.isArray(batch.requests)) {
      throw new Error('Invalid Tertium batch');
    }
    sequence = batch.sequence;
    const { history, mount, messages } = batch;
    if (batch.languageTag !== undefined) {
      try { [language] = Intl.getCanonicalLocales(batch.languageTag); } catch { language = undefined; }
      renderer.setLanguage(language);
      syncLanguage();
    }
    if (history) shell.commitHistory(history.path, history.mode);
    if (mount) install(mount, messages);
    // Commit the entire initial model before the first render. Never copy drafts into Rust.
    if (messages.length) {
      if (!processor) throw new Error('Missing Tertium renderer');
      batchWrite(() => {
        if (processor!.processMessagesWithErrors(messages).length) throw new Error('Rejected A2UI batch');
      });
    }
    // Appearance and navigation labels outlive the current surface.
    if (batch.themeMode !== undefined) container.dataset.tertiumMode = batch.themeMode;
    if (batch.drawerLabels) shell.updateLabels(batch.drawerLabels);
    if (mount) {
      shell.showRoute(history?.path ?? shell.routePath(document.location.pathname) ?? '/', mount.state);
      if (mount.state === 'page') {
        surface = processor!.getSurfaces().get(mount.surfaceId);
        if (!surface) throw new Error('Missing Tertium surface');
        if (viewAttached) renderView();
      }
    }
    if (!closed) for (const request of batch.requests) handOff(request);
  }

  function enqueue(event: Event) {
    // A wake arrives on a separate browser task. Drain only events already delivered here.
    if (closed) return;
    if (queue.length >= MAX_QUEUED_EVENTS) {
      fail();
      return;
    }
    if (event.kind === 'attached') queue.unshift(event);
    else queue.push(event);
    if (draining) return;
    draining = true;
    queueMicrotask(() => {
      try {
        while (!closed && queue.length) dispatch(queue.shift()!);
      } catch {
        fail();
      } finally {
        draining = false;
      }
    });
  }

  function visibilityChanged() {
    // Startup supplies the baseline. Report only subsequent transitions.
    const next = document.visibilityState === 'visible';
    if (next === foreground) return;
    foreground = next;
    enqueue({ kind: 'lifecycle', foreground });
  }

  function syncLanguage() {
    // Language belongs to the session, not an editable model field.
    shell.setLanguage(language);
    const page = shell.outlet.querySelector<HTMLElement>('[data-tertium-app]');
    if (!page) return;
    if (language) page.lang = language;
    else page.removeAttribute('lang');
  }

  function renderView() {
    // Attach once per page, not once per React root.
    if (root || !surface) return;
    const view = createRoot(shell.outlet);
    root = view;
    flushSync(() => view.render(<div data-tertium-app tabIndex={-1}><A2uiSurface surface={surface!} /></div>));
    syncLanguage();
    if (!attached) {
      attached = true;
      enqueue({ kind: 'attached', pageInstanceId });
      shell.outlet.querySelector<HTMLElement>('[data-tertium-app]')?.focus();
    }
  }

  function attach() {
    // The renderer keeps both pending changes and local edits while detached.
    if (closed) return;
    viewAttached = true;
    try { renderView(); } catch { fail(); }
  }

  function detach() {
    // Unmount only the React view.
    viewAttached = false;
    root?.unmount();
    root = undefined;
  }

  function clearPage() {
    // Cancel platform work before disposing the old surface.
    for (const entry of pending.values()) entry.cancel();
    pending.clear();
    root?.unmount();
    root = undefined;
    processor?.dispose();
    processor = undefined;
    surface = undefined;
    attached = false;
    pageInstanceId = 0;
    shell?.outlet.replaceChildren();
  }

  function close() {
    // Mark closed first so no callback can start another dispatch during teardown.
    if (closed) return;
    closed = true;
    queue.length = 0;
    document.removeEventListener('visibilitychange', visibilityChanged);
    try {
      session?.close();
    } finally {
      try {
        clearPage();
        shell?.dispose();
        unmountTheme?.();
      } finally {
        session?.free();
      }
    }
  }

  function fail() {
    // Never expose renderer diagnostics or action payloads, or retry uncertain writes.
    try { close(); } catch { /* The bridge may already be unusable. */ }
    const warning = document.createElement('p');
    warning.role = 'alert';
    warning.textContent = 'The app stopped. Restarting discards unsaved changes. Your last submission may have succeeded.';
    const restart = document.createElement('button');
    restart.textContent = 'Restart';
    restart.onclick = () => document.location.reload();
    container.replaceChildren(warning, restart);
  }

  try {
    session = open(() => enqueue({ kind: 'wake' }));
    sessionId = session.session_id();
    if (!validId(sessionId)) throw new Error('Invalid Tertium session ID');
    unmountTheme = mountTheme(container, theme);
    shell = mountShell(container, shellOptions, (path, mode) => enqueue({ kind: 'navigate', path, mode }));
    document.addEventListener('visibilitychange', visibilityChanged);
    enqueue({ kind: 'startup', path: shell.startupPath, foreground });
  } catch {
    fail();
  }

  return Object.assign(close, {
    attach,
    detach,
    navigate(url: string, replace = false) {
      // Only same-origin URLs can enter the local router.
      if (closed) return;
      const location = document.location;
      const destination = new URL(url, location.href);
      if (destination.protocol !== location.protocol || destination.origin !== location.origin) {
        throw new Error('Tertium navigation requires a local URL');
      }
      const path = shell.routePath(destination.pathname);
      if (path === null) throw new Error('Tertium navigation requires an in-app URL');
      enqueue({ kind: 'navigate', path, mode: replace ? 'replace' : 'push' });
    },
  });
}
