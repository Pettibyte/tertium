/** Persistent Web shell: drawer, browser history, and the route outlet. */

/** A flat list in manifest order. The session, not the drawer, checks access. */
export type ShellOptions = {
  /** Absolute deployment directory, including the trailing slash. */
  base?: string;
  drawer?: readonly { route: string; label: string }[];
};

/** Session translations cannot add or redirect manifest destinations. */
export type DrawerLabels = {
  open: string;
  close: string;
  navigation: string;
  back: string;
  entries: Record<string, string>;
};

/** `traverse` means the browser already shows the candidate URL. */
export type HistoryMode = 'push' | 'replace' | 'traverse';
type OpenRoute = (path: string, mode: HistoryMode) => void;
const EXPLICIT_ROUTE = 'tertiumRoute';

/** Create the shell once. Navigation requests enter the host's ordered queue. */
export function mountShell(container: HTMLElement, options: ShellOptions, navigate: OpenRoute) {
  const document = container.ownerDocument;
  const window = document.defaultView;
  if (!window) throw new Error('Tertium routing requires a browser window');
  const { history, location } = window;
  const base = options.base ?? '/';
  const prefix = base.slice(0, -1);
  // Only browser URLs carry the deployment prefix. Rust always sees app routes.
  function routePath(pathname: string) {
    return pathname.startsWith(base) ? pathname.slice(prefix.length) : null;
  }
  const initial = routePath(location.pathname);
  if (initial === null) throw new Error('Tertium started outside its deployment directory');
  const shell = document.createElement('div');
  shell.dataset.tertiumShell = '';
  const outlet = document.createElement('div');
  outlet.dataset.tertiumOutlet = '';
  let dismissDrawer = () => {};
  let updateLabels = (_labels: DrawerLabels) => {};
  const links: [HTMLAnchorElement, string][] = [];

  if (options.drawer?.length) {
    const trigger = document.createElement('button');
    trigger.type = 'button';
    trigger.className = 'tertium-drawer-toggle';
    trigger.setAttribute('aria-label', 'Open navigation');
    trigger.setAttribute('aria-haspopup', 'dialog');
    trigger.setAttribute('aria-expanded', 'false');

    const drawer = document.createElement('dialog');
    drawer.setAttribute('aria-label', 'Navigation');
    drawer.className = 'tertium-drawer';
    const dismiss = document.createElement('button');
    dismiss.type = 'button';
    // The modal makes the trigger inert. Its close button occupies the same spot.
    dismiss.className = trigger.className;
    dismiss.setAttribute('aria-label', 'Close navigation');
    dismiss.autofocus = true;
    const nav = document.createElement('nav');
    nav.setAttribute('aria-label', 'Pages');
    const list = document.createElement('ul');
    for (const { route, label } of options.drawer) {
      const item = document.createElement('li');
      const link = document.createElement('a');
      link.href = location.origin + prefix + route;
      link.textContent = label;
      links.push([link, route]);
      item.append(link);
      list.append(item);
    }
    // Update nodes in place so a language change does not discard focus.
    updateLabels = labels => {
      trigger.setAttribute('aria-label', labels.open);
      dismiss.setAttribute('aria-label', labels.close);
      drawer.setAttribute('aria-label', labels.navigation);
      nav.setAttribute('aria-label', labels.navigation);
      links.forEach(([link, route], index) => {
        link.textContent = labels.entries[route] ?? options.drawer![index].label;
      });
    };
    nav.append(list);
    drawer.append(dismiss, nav);
    shell.append(trigger, drawer);

    // Native modal behavior makes the outlet inert while the drawer is open.
    trigger.onclick = () => {
      drawer.showModal();
      trigger.setAttribute('aria-expanded', 'true');
    };
    dismissDrawer = () => {
      if (!drawer.open) return;
      drawer.close();
      trigger.setAttribute('aria-expanded', 'false');
      trigger.focus();
    };
    dismiss.onclick = dismissDrawer;
    drawer.onclick = event => {
      // Backdrop clicks target the dialog, as do clicks in its empty padding.
      if (event.target === drawer && event.clientX >= drawer.getBoundingClientRect().right) dismissDrawer();
    };
    drawer.oncancel = event => {
      event.preventDefault();
      dismissDrawer();
    };
  }

  function clicked(event: MouseEvent) {
    if (event.defaultPrevented || event.button !== 0 || event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
    let link = (event.target as Element | null)?.closest?.('a[href]');
    // Some renderers place link text in a shadow root. Find its link on the event path.
    link ??= event.composedPath().find((node): node is Element => (node as Element).matches?.('a[href]')) ?? null;
    if (!link || link.hasAttribute('download')) return;
    const target = link.getAttribute('target') ?? document.querySelector('base[target]')?.getAttribute('target');
    if (target && target.toLowerCase() !== '_self') return;
    const href = link.getAttribute('href');
    if (!href || href.trimStart().startsWith('#')) return;
    let url: URL;
    try {
      url = new URL(href, document.baseURI);
    } catch {
      return; // Leave invalid links to the browser.
    }
    if (url.protocol !== location.protocol || url.origin !== location.origin) return;
    const path = routePath(url.pathname);
    if (path === null) return; // Another app may share this origin.
    event.preventDefault();
    dismissDrawer();
    navigate(path, 'push');
  }

  function popped() {
    // Browser history entries already contain the deployment directory.
    const path = routePath(location.pathname);
    if (path !== null) navigate(path, 'traverse');
  }

  shell.append(outlet);
  container.replaceChildren(shell);
  shell.addEventListener('click', clicked);
  window.addEventListener('popstate', popped);

  return {
    outlet,
    updateLabels,
    setLanguage(language?: string) {
      // The drawer and controls inherit the session language, not the document default.
      if (language) shell.lang = language;
      else shell.removeAttribute('lang');
    },
    // A fresh root can ask the app for a saved route. An app-written root is explicit.
    startupPath: initial !== '/' || history.state?.[EXPLICIT_ROUTE] === true ? initial : null,
    routePath,
    // Rust has resolved this path. Only this step changes browser history.
    commitHistory(path: string, mode: HistoryMode) {
      if (!path.startsWith('/')) throw new Error('Invalid Tertium route path');
      // A redirect during Back or Forward replaces the current entry, never pushes.
      if (mode === 'traverse') {
        if (location.pathname === prefix + path) return;
        mode = 'replace';
      }
      if (mode !== 'push' && mode !== 'replace') throw new Error('Invalid Tertium history mode');
      // Concatenate the origin so a path starting with two slashes stays on this origin.
      const url = location.origin + prefix + path;
      const state = { [EXPLICIT_ROUTE]: true };
      if (mode === 'push') history.pushState(state, '', url);
      else history.replaceState(state, '', url);
    },
    showRoute(path: string, state: 'page' | 'notFound' | 'forbidden') {
      dismissDrawer();
      for (const [link, route] of links) {
        if (state === 'page' && route === path) link.setAttribute('aria-current', 'page');
        else link.removeAttribute('aria-current');
      }
      if (state === 'page') return;
      const heading = document.createElement('h1');
      heading.textContent = state === 'notFound' ? 'Page not found' : 'Access denied';
      heading.tabIndex = -1;
      outlet.append(heading);
      heading.focus();
    },
    dispose() {
      window.removeEventListener('popstate', popped);
      shell.removeEventListener('click', clicked);
      shell.remove();
    },
  };
}
