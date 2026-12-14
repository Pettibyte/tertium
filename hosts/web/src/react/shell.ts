/** Persistent Web shell: drawer, browser history, and the route outlet. */

/** A flat list in manifest order. The session, not the drawer, checks access. */
export type ShellOptions = {
  drawer?: readonly { route: string; label: string }[];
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
  const shell = document.createElement('div');
  shell.dataset.tertiumShell = '';
  const outlet = document.createElement('div');
  outlet.dataset.tertiumOutlet = '';
  let dismissDrawer = () => {};
  const links: [HTMLAnchorElement, string][] = [];

  if (options.drawer?.length) {
    const trigger = document.createElement('button');
    trigger.type = 'button';
    trigger.textContent = 'Open navigation';
    trigger.setAttribute('aria-haspopup', 'dialog');
    trigger.setAttribute('aria-expanded', 'false');

    const drawer = document.createElement('dialog');
    drawer.setAttribute('aria-label', 'Navigation');
    drawer.className = 'tertium-drawer';
    const dismiss = document.createElement('button');
    dismiss.type = 'button';
    dismiss.textContent = 'Close navigation';
    dismiss.autofocus = true;
    const nav = document.createElement('nav');
    nav.setAttribute('aria-label', 'Pages');
    const list = document.createElement('ul');
    for (const { route, label } of options.drawer) {
      const item = document.createElement('li');
      const link = document.createElement('a');
      link.href = route;
      link.textContent = label;
      links.push([link, route]);
      item.append(link);
      list.append(item);
    }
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
    event.preventDefault();
    dismissDrawer();
    navigate(url.pathname, 'push');
  }

  function popped() {
    navigate(location.pathname, 'traverse');
  }

  shell.append(outlet);
  container.replaceChildren(shell);
  shell.addEventListener('click', clicked);
  window.addEventListener('popstate', popped);

  return {
    outlet,
    // A fresh root can ask the app for a saved route. An app-written root is explicit.
    startupPath: location.pathname !== '/' || history.state?.[EXPLICIT_ROUTE] === true ? location.pathname : null,
    // Rust has resolved this path. Only this step changes browser history.
    commitHistory(path: string, mode: HistoryMode) {
      if (!path.startsWith('/')) throw new Error('Invalid Tertium route path');
      // A redirect during Back or Forward replaces the current entry, never pushes.
      if (mode === 'traverse') {
        if (location.pathname === path) return;
        mode = 'replace';
      }
      if (mode !== 'push' && mode !== 'replace') throw new Error('Invalid Tertium history mode');
      // Concatenate the origin so a path starting with two slashes stays on this origin.
      const url = location.origin + path;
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
