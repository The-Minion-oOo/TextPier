function wireToast(find, announce, focus = (element) => element.focus()) {
  const duration = find('duration');
  const message = find('toast-message');
  const muted = find('toast-muted');
  const mute = find('mute');
  const unmute = find('unmute');
  const copy = find('copy');
  const copyLabel = find('copy-label') ?? copy.children[0];
  const copiedLabel = find('copied-label') ?? copy.children[1];
  const durationValue = find('duration-value');
  const mutedText = {
    hour: 'Muted for 1 hour',
    eight: 'Muted for 8 hours',
    tomorrow: 'Muted until tomorrow',
    always: 'Muted always',
  };
  let copyTimer;

  function clearCopy() {
    clearTimeout(copyTimer);
    copyLabel.hidden = false;
    copiedLabel.hidden = true;
    copy.setAttribute('aria-label', copyLabel.textContent);
  }

  function updateDuration() {
    const label = duration.selectedOptions[0].textContent;
    if (durationValue) durationValue.textContent = label;
    return label;
  }

  duration.addEventListener('change', () => announce(updateDuration()));
  copy.addEventListener('click', () => {
    clearTimeout(copyTimer);
    copyLabel.hidden = true;
    copiedLabel.hidden = false;
    copy.setAttribute('aria-label', copiedLabel.textContent);
    announce('Copied in the demo. Your clipboard did not change.');
    copyTimer = setTimeout(clearCopy, 2000);
  });
  mute.addEventListener('click', () => {
    clearCopy();
    const text = mutedText[duration.value];
    find('muted-duration').textContent = text;
    message.hidden = true;
    muted.hidden = false;
    focus(unmute);
    announce(text);
  });
  unmute.addEventListener('click', () => {
    muted.hidden = true;
    message.hidden = false;
    focus(mute);
    announce('Conversation unmuted.');
  });

  return (focusDuration = true) => {
    clearCopy();
    duration.selectedIndex = 0;
    updateDuration();
    muted.hidden = true;
    message.hidden = false;
    if (focusDuration) focus(duration);
  };
}

const demos = {
  toast: (find, announce) => wireToast(find, announce),

  taskbar(find, announce) {
    const preview = find('preview');
    const jump = find('jump');
    const previewToggle = find('preview-toggle');
    const jumpToggle = find('jump-toggle');
    const pause = find('pause');
    const compact = find('compact');
    let paused = false;
    let compacted = false;

    function show(panel) {
      preview.hidden = panel !== 'preview';
      jump.hidden = panel !== 'tasks';
      previewToggle.setAttribute('aria-expanded', String(!preview.hidden));
      jumpToggle.setAttribute('aria-expanded', String(!jump.hidden));
    }

    function showPreviewState() {
      for (const [button, active] of [[pause, paused], [compact, compacted]]) {
        const [before, after] = button.children;
        before.hidden = active;
        after.hidden = !active;
        const label = (active ? after : before).getAttribute('aria-label');
        button.setAttribute('aria-label', label);
        button.title = label;
      }
      preview.toggleAttribute('data-compact-state', compacted);
      find('preview-status').hidden = !paused;
    }

    previewToggle.addEventListener('click', () => {
      const opening = preview.hidden;
      show(opening ? 'preview' : null);
      if (opening) pause.focus();
      announce(opening ? 'Preview open.' : 'Preview closed.');
    });
    find('preview-close').addEventListener('click', () => {
      show(null);
      previewToggle.focus();
      announce('Preview closed.');
    });
    jumpToggle.addEventListener('click', () => {
      show(jump.hidden ? 'tasks' : null);
      announce(jump.hidden ? 'Tasks closed.' : 'Tasks open.');
    });
    pause.addEventListener('click', () => {
      paused = !paused;
      showPreviewState();
      announce(paused ? 'Notifications paused.' : 'Notifications resumed.');
    });
    compact.addEventListener('click', () => {
      compacted = !compacted;
      showPreviewState();
      announce(compacted ? 'Compact preview.' : 'Normal preview.');
    });
    showPreviewState();

    return () => {
      paused = false;
      compacted = false;
      showPreviewState();
      show('preview');
      previewToggle.focus();
    };
  },

  settings(find, announce, row) {
    const all = (selector) => [...row.querySelectorAll(selector)];
    const setting = (name) => all('[data-setting="' + name + '"]');
    const form = find('form');
    const panels = find('panels');
    const tabs = all('[role="tab"]');
    const words = Object.fromEntries([...find('words').content.children].map((word) =>
      [word.dataset.label, word.textContent]));
    // Take the version from the download link so releases don't need to change the demo.
    const version = document.querySelector('a[href*="/releases/download/"]').href.match(/\/v([\d.]+)\//)[1];
    for (const element of all('[data-version]')) element.textContent = version;

    // A few settings appear on two tabs. Write their choices once in the page.
    for (const name of ['quiet-hours', 'hello']) {
      const [first, second] = setting(name);
      second.append(...[...first.options].map((option) => option.cloneNode(true)));
    }
    const [overviewMutes, allMutes] = all('[data-mutes]');
    allMutes.append(...[...overviewMutes.children].map((item) => item.cloneNode(true)));

    let paused = false;
    let showPreviews = true;

    function openTab(tab, focus) {
      for (const other of tabs) {
        const selected = other === tab;
        other.setAttribute('aria-selected', String(selected));
        other.tabIndex = selected ? 0 : -1;
        document.getElementById(other.getAttribute('aria-controls')).hidden = !selected;
      }
      panels.scrollTop = 0;
      if (focus) tab.focus();
    }

    function renderDay() {
      const range = setting('quiet-hours')[0].value;
      const [start, end] = range.split('-').map(Number);
      const spans = !range ? [] : start < end ? [[start, end]] : [[0, end], [start, 24]];
      const clock = (hour) => String(hour).padStart(2, '0') + ':00';
      const percent = (hours) => (hours / 24) * 100 + '%';
      find('quiet-status').textContent = paused ? words.paused_until.replace('{time}', 'Oct 17 17:12')
        : range ? words.quiet_from.replace('{time}', clock(start)) : words.quiet_off;
      find('day-track').replaceChildren(...spans.map(([from, to]) => {
        const span = document.createElement('i');
        span.style.left = percent(from);
        span.style.width = percent(to - from);
        return span;
      }));
      const labels = find('day-labels');
      labels.replaceChildren(labels.firstElementChild, ...(range ? [start, end] : []).filter(Boolean).map((hour) => {
        const label = document.createElement('span');
        label.textContent = clock(hour);
        label.style.left = 'clamp(18px, ' + percent(hour) + ', 100% - 18px)';
        return label;
      }));
    }

    function render() {
      const locked = setting('hello')[0].value !== 'off';
      for (const previews of setting('previews')) {
        previews.disabled = locked;
        previews.checked = !locked && showPreviews;
      }
      for (const note of all('[data-previews-locked]')) note.hidden = !locked;

      const second = setting('second-account')[0].checked;
      find('unread').textContent = words.unread_messages.replace('{count}', second ? 3 : 2);
      find('unread-main').textContent = second ? words.count_unread_main : words.count_unread;
      find('second-cell').hidden = !second;
      for (const button of all('[data-pause]')) {
        button.textContent = paused ? words.resume_notifications : words.pause_hour;
      }

      const muted = overviewMutes.querySelectorAll('[data-muted-sender]:not([hidden])').length;
      find('muted-count').textContent = muted;
      find('unmute-all').disabled = muted === 0;
      for (const empty of all('[data-no-muted]')) empty.hidden = muted > 0;
      renderDay();
    }

    function unmute(items, list) {
      for (const item of items) item.hidden = true;
      render();
      (list.querySelector('[data-muted-sender]:not([hidden]) button') ?? list.querySelector('[data-no-muted]')).focus();
    }

    for (const [index, tab] of tabs.entries()) {
      tab.addEventListener('click', () => openTab(tab));
      tab.addEventListener('keydown', (event) => {
        const next = { ArrowRight: index + 1, ArrowLeft: index - 1, Home: 0, End: -1 }[event.key];
        if (next === undefined) return;
        event.preventDefault();
        openTab(tabs.at(next % tabs.length), true);
      });
    }
    form.addEventListener('change', ({ target }) => {
      const { setting: name } = target.dataset;
      const checkbox = target.type === 'checkbox';
      for (const control of setting(name)) {
        if (checkbox) control.checked = target.checked;
        else control.selectedIndex = target.selectedIndex;
      }
      if (name === 'previews') showPreviews = target.checked;
      render();
      const label = target.labels[0].querySelector('[data-label]').textContent;
      if (checkbox) announce(label + (target.checked ? ' on.' : ' off.'));
      else if (name === 'hello' && target.value !== 'off') announce('Windows Hello hides message previews.');
      else announce(label + ' set to ' + target.selectedOptions[0].textContent + '.');
    });
    for (const button of all('[data-remove-mute]')) {
      button.addEventListener('click', () => {
        const { mutedSender } = button.parentElement.dataset;
        unmute(all('[data-muted-sender="' + mutedSender + '"]'), button.closest('[data-mutes]'));
        announce('Conversation unmuted.');
      });
    }
    find('unmute-all').addEventListener('click', () => {
      unmute(all('[data-muted-sender]'), allMutes);
      announce('All conversations unmuted.');
    });
    for (const button of all('[data-pause]')) {
      button.addEventListener('click', () => {
        paused = !paused;
        render();
        announce(paused ? 'Notifications paused.' : 'Notifications resumed.');
      });
    }
    for (const button of all('[data-tell]')) {
      button.addEventListener('click', () => announce(button.dataset.tell));
    }
    find('controls').disabled = false;
    render();

    return () => {
      form.reset();
      paused = false;
      showPreviews = true;
      for (const item of all('[data-muted-sender]')) item.hidden = false;
      render();
      openTab(tabs[0], true);
    };
  },

  accounts(find, announce, row) {
    const accounts = find('accounts');
    const locked = find('locked');
    const lock = find('lock');
    const verify = find('verify');
    const windows = [...row.querySelectorAll('[data-account]')];

    function bringToFront(front) {
      for (const window of windows) {
        const active = window === front;
        window.toggleAttribute('data-front', active);
        window.querySelector('button').setAttribute('aria-pressed', String(active));
      }
    }

    for (const window of windows) {
      window.addEventListener('click', () => {
        bringToFront(window);
        window.querySelector('button').focus();
        announce(window.dataset.account === 'first'
          ? 'First account in front.'
          : 'Second account in front.');
      });
    }
    lock.addEventListener('click', () => {
      accounts.hidden = true;
      locked.hidden = false;
      verify.focus();
      announce('Both account windows are locked.');
    });
    verify.addEventListener('click', () => {
      locked.hidden = true;
      accounts.hidden = false;
      lock.focus();
      announce('Both account windows are visible.');
    });

    return () => {
      locked.hidden = true;
      accounts.hidden = false;
      const second = windows[1];
      bringToFront(second);
      second.querySelector('button').focus();
    };
  },
};

function wireDesktop(desktop) {
  const find = (name) => desktop.querySelector('[data-' + name + ']');
  const action = (name) => desktop.querySelector('[data-hero-action="' + name + '"]');
  const hint = desktop.nextElementSibling;
  const reset = hint.querySelector('button');
  const status = hint.querySelector('[role="status"]');
  const main = find('hero-window');
  const toast = find('toast-message');
  const menu = desktop.querySelector('.hero-menu');
  const taskbar = desktop.querySelector('.taskbar');
  const tray = action('tray');
  const taskbarButton = action('taskbar');
  const maximize = action('maximize');
  const picker = action('conversations');
  const thread = main.querySelector('.msgs');
  const title = main.querySelector('.t-head');
  const titleAvatar = title.querySelector('.av');
  const titleName = title.querySelector('b');
  const mayaMessages = [...thread.children].map((element) => [element.className, element.textContent]);
  // Reserve the original window's space in the stacked layout.
  const windowSizer = main.cloneNode(true);
  windowSizer.classList.add('hero-window-sizer');
  windowSizer.removeAttribute('data-hero-window');
  windowSizer.removeAttribute('id');
  windowSizer.inert = true;
  windowSizer.setAttribute('aria-hidden', 'true');
  for (const element of windowSizer.querySelectorAll('[data-hero-live], [hidden]')) element.remove();
  for (const element of windowSizer.querySelectorAll('[id]')) element.removeAttribute('id');
  main.after(windowSizer);
  const mobile = matchMedia('(max-width: 640px), (pointer: coarse)');
  const words = Object.fromEntries([...find('hero-words').content.children].map((word) =>
    [word.dataset.label, word.textContent]));
  const chats = [...desktop.querySelectorAll('[data-hero-chat]')];
  const samples = [
    { history: mayaMessages, reply: 'I’ll bring the dessert.' },
    { history: [['in', 'Photos from the trip'], ['in', 'The trail by the lake was my favorite.']], reply: 'Send me that one.' },
    { history: [['in', 'Sam: Chapter 9 is wild'], ['out', 'I just finished it.']], reply: 'Let’s talk about it on Friday.' },
    { history: [['in', 'Thanks for the help'], ['out', 'Anytime.']], reply: 'Let me know how it goes.' },
    { history: [['in', 'Your order is ready']], reply: 'I’ll stop by this afternoon.' },
  ];
  const mobileMenu = find('hero-mobile-menu');
  const menuItems = [...menu.querySelectorAll('[data-hero-item]')].map((item) => {
    const label = item.firstElementChild;
    const button = item.querySelector('button');
    const largeButton = button.cloneNode();
    largeButton.className = 'hero-button';
    largeButton.removeAttribute('data-hero-menu-action');
    largeButton.textContent = label.textContent;
    mobileMenu.append(largeButton);
    return { item, label, button, largeButton, initialLabel: label.textContent };
  });

  function initialState() {
    return {
      mode: 'open', layout: 'normal', chat: 0, unread: new Set([0, 1]), sent: new Set(),
      menu: true, expandedMenu: false, picker: false, second: 'enabled', secondFront: false, onTop: false,
      paused: false, dismissed: false, card: null,
    };
  }

  let state = initialState();
  const focus = (element) => element.focus({ preventScroll: true });
  function announce(message) {
    status.textContent = message;
    reset.hidden = false;
  }

  const duration = find('duration');
  const options = document.querySelector('[data-demo="toast"] [data-duration]').options;
  duration.replaceChildren(...Array.from(options, (option) => option.cloneNode(true)));
  const restoreToast = wireToast(find, announce, focus);

  function renderChat(changed) {
    const active = chats[state.chat];
    const avatar = active.parentElement.querySelector('.av');
    titleAvatar.className = avatar.className;
    titleAvatar.textContent = avatar.textContent;
    titleName.textContent = active.getAttribute('aria-label');
    const { history, reply } = samples[state.chat];
    const messages = state.sent.has(state.chat) ? [...history, ['out', reply]] : history;
    thread.replaceChildren(...messages.map(([direction, text]) => {
      const message = document.createElement('p');
      message.className = direction;
      message.textContent = text;
      return message;
    }));
    thread.toggleAttribute('data-hero-thread-changed', changed);
    if (changed) thread.scrollTop = thread.scrollHeight;
    action('send').setAttribute('aria-disabled', String(state.sent.has(state.chat)));
  }

  function render() {
    const visible = state.mode === 'open';
    const running = state.mode !== 'quit';
    const maximized = state.layout === 'maximized';
    const secondOpen = visible && state.second === 'open' && !maximized;
    main.hidden = !visible;
    taskbar.hidden = !running;
    taskbarButton.parentElement.hidden = state.mode === 'tray' || !running;
    taskbarButton.setAttribute('aria-expanded', String(visible));
    maximize.setAttribute('aria-label', maximized ? 'Restore' : 'Maximize');
    find('hero-restore-mark').toggleAttribute('hidden', !maximized);
    find('hero-max-mark').toggleAttribute('hidden', maximized);
    find('hero-second').hidden = !secondOpen;
    action('main-front').hidden = !secondOpen;
    action('main-front').setAttribute('aria-pressed', String(!state.secondFront));
    action('second-front').setAttribute('aria-pressed', String(state.secondFront));
    find('hero-start').hidden = running;
    desktop.dataset.layout = state.layout;
    desktop.toggleAttribute('data-second-visible', secondOpen);
    desktop.toggleAttribute('data-second-front', secondOpen && state.secondFront);
    desktop.toggleAttribute('data-chat-picker', state.picker);
    picker.setAttribute('aria-expanded', String(state.picker));
    desktop.toggleAttribute('data-toast-suppressed', !running || state.paused || state.dismissed);
    menu.hidden = !running || !state.menu;
    mobileMenu.hidden = !state.expandedMenu;
    desktop.toggleAttribute('data-menu-expanded', state.expandedMenu);
    tray.setAttribute('aria-expanded', String(!menu.hidden));
    find('hero-card').hidden = state.card === null;
    find('hero-update-title').hidden = state.card !== 'updates';
    find('hero-update-copy').hidden = state.card !== 'updates';
    find('hero-example-status').hidden = state.card !== 'updates';
    find('hero-find-title').hidden = state.card !== 'find';
    find('hero-find-copy').hidden = state.card !== 'find';

    const unread = state.unread.size;
    const badge = find('hero-count');
    badge.textContent = unread;
    badge.hidden = unread === 0;
    desktop.toggleAttribute('data-no-unread', unread === 0);
    const tooltip = unread ? words.tray_unread.replace('{count}', unread) : 'TextPier';
    tray.title = state.paused ? tooltip + '\n' + words.paused_until.replace('{time}', '5:12 PM') : tooltip;
    find('hero-tray-status').textContent = tray.title;
    tray.setAttribute('aria-describedby', 'hero-tray-status');

    for (const [index, chat] of chats.entries()) {
      chat.setAttribute('aria-current', String(state.chat === index));
      chat.parentElement.classList.toggle('on', state.chat === index);
      const dot = chat.parentElement.querySelector('.dot');
      if (dot) dot.hidden = !state.unread.has(index);
    }
    for (const entry of menuItems) {
      const key = entry.item.dataset.heroItem;
      let label = entry.initialLabel;
      if (key === 'compact' && state.layout === 'compact') label = words.normal_window;
      if (key === 'pause' && state.paused) label = words.resume_notifications;
      entry.label.textContent = label;
      entry.button.setAttribute('aria-label', label);
      entry.largeButton.textContent = label;
      entry.largeButton.setAttribute('aria-label', label);
      if (key === 'top') {
        entry.item.classList.toggle('check', state.onTop);
        entry.button.setAttribute('aria-pressed', String(state.onTop));
        entry.largeButton.setAttribute('aria-pressed', String(state.onTop));
      }
      if (key === 'second') {
        entry.item.classList.toggle('check', state.second !== 'off');
        entry.largeButton.toggleAttribute('data-checked', state.second !== 'off');
        entry.button.setAttribute('aria-expanded', String(secondOpen));
        entry.largeButton.setAttribute('aria-expanded', String(secondOpen));
      }
    }
  }

  function closeMenu() {
    state.menu = false;
    state.expandedMenu = false;
  }

  function showMenuControls() {
    state.expandedMenu = mobile.matches;
    render();
    const first = menuItems[0];
    focus(state.expandedMenu ? first.largeButton : first.button);
  }

  function openMain() {
    state.mode = 'open';
    closeMenu();
  }

  function useMenu(key) {
    closeMenu();
    let message;
    switch (key) {
      case 'open':
        openMain();
        message = 'TextPier window open.';
        break;
      case 'reload':
        state.chat = 0;
        renderChat(true);
        message = 'Returned to Maya.';
        break;
      case 'compact':
        state.layout = state.layout === 'compact' ? 'normal' : 'compact';
        state.picker = false;
        message = state.layout === 'compact' ? 'Compact window.' : 'Normal window.';
        break;
      case 'top':
        state.onTop = !state.onTop;
        message = state.onTop ? 'Keep on top on.' : 'Keep on top off.';
        break;
      case 'pause':
        state.paused = !state.paused;
        message = state.paused ? 'Notifications paused.' : 'Notifications resumed.';
        break;
      case 'second':
        state.second = state.second === 'open' ? 'off' : 'open';
        state.secondFront = false;
        if (state.second === 'open') {
          openMain();
          if (state.layout === 'maximized') state.layout = 'normal';
        }
        message = state.second === 'open' ? 'Second account open.' : 'Second account off.';
        break;
      case 'settings':
      case 'about': {
        document.getElementById(key === 'about' ? 'demo-tab-about' : 'demo-tab-overview').click();
        const heading = document.getElementById('demo-settings-title');
        render();
        focus(heading);
        heading.scrollIntoView({ block: 'start' });
        announce(key === 'about' ? 'About tab in the Settings demo.' : 'Settings demo.');
        return;
      }
      case 'find':
        openMain();
        state.card = 'find';
        message = find('hero-find-copy').textContent;
        break;
      case 'updates':
        state.card = key;
        message = 'TextPier update example.';
        break;
      case 'quit':
        state.mode = 'quit';
        state.card = null;
        state.picker = false;
        message = 'TextPier quit.';
        break;
    }
    render();
    focus(state.mode === 'quit' ? action('start') : state.card ? action('dismiss-card') : tray);
    announce(message);
  }

  function handleAction(event) {
    const button = event.target.closest('[data-hero-action]');
    if (!button) return;
    const { heroAction: key } = button.dataset;
    if (menuItems.some(({ item }) => item.dataset.heroItem === key)) {
      useMenu(key);
      return;
    }

    let message;
    let moveFocus;
    switch (key) {
      case 'chat': {
        const index = chats.indexOf(button);
        state.chat = index;
        const read = state.unread.delete(index);
        if (state.picker) moveFocus = picker;
        state.picker = false;
        renderChat(true);
        message = titleName.textContent + ' opened.' + (read ? ' ' + state.unread.size + ' unread.' : '');
        break;
      }
      case 'conversations':
        state.picker = !state.picker;
        moveFocus = state.picker ? chats[state.chat] : picker;
        message = state.picker ? 'Conversations open.' : 'Conversations closed.';
        break;
      case 'send':
        if (state.sent.has(state.chat)) return;
        state.sent.add(state.chat);
        renderChat(true);
        message = 'Example reply added.';
        break;
      case 'minimize':
      case 'close':
      case 'taskbar':
        state.mode = key === 'close' ? 'tray'
          : key === 'taskbar' && state.mode !== 'open' ? 'open' : 'minimized';
        state.picker = false;
        closeMenu();
        moveFocus = state.mode === 'tray' ? tray : taskbarButton;
        message = { open: 'TextPier window open.', tray: 'TextPier moved to the tray.',
          minimized: 'TextPier minimized.' }[state.mode];
        break;
      case 'maximize':
        state.layout = state.layout === 'maximized' ? 'normal' : 'maximized';
        state.secondFront = false;
        closeMenu();
        message = state.layout === 'maximized' ? 'Window maximized.' : 'Window restored.';
        break;
      case 'main-front':
      case 'second-front':
        state.secondFront = key === 'second-front';
        message = state.secondFront ? 'Second account in front.' : 'Main window in front.';
        break;
      case 'tray':
        if (state.menu) closeMenu();
        else {
          state.menu = true;
          showMenuControls();
        }
        message = state.menu ? 'Tray menu open.' : 'Tray menu closed.';
        break;
      case 'expand-menu':
        showMenuControls();
        message = 'Tray menu controls open.';
        break;
      case 'message':
        openMain();
        state.dismissed = true;
        moveFocus = maximize;
        message = 'TextPier window open.';
        break;
      case 'dismiss':
        state.dismissed = true;
        moveFocus = tray;
        message = 'Notification closed.';
        break;
      case 'dismiss-card':
        state.card = null;
        moveFocus = tray;
        message = 'Card closed.';
        break;
      case 'start':
        openMain();
        moveFocus = taskbarButton;
        message = 'TextPier started.';
        break;
      default:
        return;
    }
    render();
    if (moveFocus) focus(moveFocus);
    announce(message);
  }

  desktop.addEventListener('click', handleAction);
  main.addEventListener('click', (event) => {
    if (!state.secondFront || event.target.closest('[data-hero-action="main-front"]')) return;
    state.secondFront = false;
    render();
    announce('Main window in front.');
  });
  desktop.addEventListener('keydown', (event) => {
    if (event.key !== 'Escape') return;
    if (state.menu) {
      closeMenu();
      announce('Tray menu closed.');
      focus(tray);
    } else if (state.picker) {
      state.picker = false;
      announce('Conversations closed.');
      focus(picker);
    } else if (state.card) {
      state.card = null;
      announce('Card closed.');
      focus(tray);
    } else return;
    event.preventDefault();
    render();
  });
  reset.addEventListener('click', () => {
    state = initialState();
    renderChat(false);
    restoreToast(false);
    render();
    reset.hidden = true;
    status.textContent = 'Desktop demo reset.';
    focus(tray);
  });
  for (const element of desktop.querySelectorAll('[data-hero-live]')) element.hidden = false;
  desktop.setAttribute('role', 'region');
  desktop.setAttribute('aria-label', 'TextPier desktop demo');
  hint.hidden = false;
  render();
}

wireDesktop(document.querySelector('[data-hero-desktop]'));

for (const row of document.querySelectorAll('[data-demo]')) {
  const find = (name) => row.querySelector('[data-' + name + ']');
  const status = find('status');
  const reset = find('reset');
  const announce = (message) => {
    status.textContent = message;
    reset.hidden = false;
  };
  const restore = demos[row.dataset.demo](find, announce, row);

  reset.addEventListener('click', () => {
    restore();
    reset.hidden = true;
    status.textContent = 'Demo reset.';
  });
  for (const element of row.querySelectorAll('[data-demo-static]')) element.hidden = true;
  for (const element of row.querySelectorAll('[data-demo-live]')) element.hidden = false;
}

for (const button of document.querySelectorAll('[data-copy-command]')) {
  const command = document.getElementById(button.dataset.copyCommand);
  const status = button.nextElementSibling;
  button.addEventListener('click', async () => {
    try {
      await navigator.clipboard.writeText(command.textContent);
      status.textContent = command.id === 'verify-command'
        ? 'Copied. Replace VERSION with the version you downloaded.'
        : 'Copied. Paste into PowerShell.';
    } catch {
      getSelection().selectAllChildren(command);
      status.textContent = 'Press Ctrl+C to copy the selected command.';
    }
  });
  button.hidden = false;
}
