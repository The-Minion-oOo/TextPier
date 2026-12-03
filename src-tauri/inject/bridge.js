(() => {
  if (window.top !== window || location.origin !== 'https://messages.google.com') return;

  const invoke = async (command, args) => {
    try {
      await window.__TAURI_INTERNALS__?.invoke(command, args);
    } catch {
      // A failed call must leave the page usable.
    }
  };

  // Read the page title only when the head changes.
  const watchTitle = () => {
    try {
      if (!document.head) return;
      let sent;
      let queued;
      let timer;

      const countChanged = () => {
        const match = /^\((\d+)\)/.exec(document.title);
        const count = match ? Math.min(Number(match[1]), 999) : 0;
        if (count === queued) return;

        queued = count;
        clearTimeout(timer);
        if (count !== sent) {
          timer = setTimeout(() => {
            sent = count;
            void invoke('set_unread', { count });
          }, 300);
        }
      };

      new MutationObserver(countChanged).observe(document.head, {
        childList: true, subtree: true, characterData: true,
      });
      countChanged();
    } catch {
      // The window still works if the title watcher cannot start.
    }
  };

  if (document.head) watchTitle();
  else document.addEventListener('DOMContentLoaded', watchTitle, { once: true });

  const notify = async (title, options) => {
    try {
      await invoke('notify', { title: String(title ?? ''), body: String(options?.body ?? '') });
    } catch {
      // Invalid notification arguments must not affect the page.
    }
  };

  // Forward the notification that the page already requested.
  try {
    window.Notification = class {
      static permission = 'granted';
      static async requestPermission() { return 'granted'; }
      constructor(title, options) { void notify(title, options); }
      close() {}
      addEventListener() {}
    };
  } catch {
    // Some pages or runtimes do not let the constructor be replaced.
  }

  try {
    const registration = window.ServiceWorkerRegistration?.prototype;
    if (typeof registration?.showNotification === 'function') registration.showNotification = notify;
  } catch {
    // A service worker is optional.
  }
})();
