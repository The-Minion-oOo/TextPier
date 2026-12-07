const demos = {
  toast(find, announce) {
    const duration = find('duration');
    const message = find('toast-message');
    const muted = find('toast-muted');
    const mute = find('mute');
    const unmute = find('unmute');
    const copy = find('copy');
    const [copyLabel, copiedLabel] = copy.children;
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
    }

    duration.addEventListener('change', () => announce(duration.selectedOptions[0].textContent));
    copy.addEventListener('click', () => {
      clearTimeout(copyTimer);
      copyLabel.hidden = true;
      copiedLabel.hidden = false;
      announce('Copied in the demo. Your clipboard did not change.');
      copyTimer = setTimeout(clearCopy, 2000);
    });
    mute.addEventListener('click', () => {
      clearCopy();
      const text = mutedText[duration.value];
      find('muted-duration').textContent = text;
      message.hidden = true;
      muted.hidden = false;
      unmute.focus();
      announce(text);
    });
    unmute.addEventListener('click', () => {
      muted.hidden = true;
      message.hidden = false;
      mute.focus();
      announce('Conversation unmuted.');
    });

    return () => {
      clearCopy();
      duration.selectedIndex = 0;
      muted.hidden = true;
      message.hidden = false;
      duration.focus();
    };
  },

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
    const hello = find('hello');
    const previews = find('show-previews');
    const senders = [...row.querySelectorAll('[data-muted-sender]')];
    const unmuteAll = find('unmute-all');
    const empty = find('no-muted');
    const settings = [...row.querySelectorAll('[data-setting]')];
    const initial = settings.map((control) => control.type === 'checkbox'
      ? control.checked
      : control.selectedIndex);
    const initialHello = hello.selectedIndex;
    let showPreviews = previews.checked;

    function showHelloState() {
      previews.disabled = hello.value !== 'off';
      previews.checked = !previews.disabled && showPreviews;
    }

    function showMutedState() {
      const next = senders.find((sender) => !sender.hidden);
      empty.hidden = Boolean(next);
      unmuteAll.disabled = !next;
      (next?.querySelector('button') ?? empty).focus();
    }

    for (const control of settings) {
      control.addEventListener('change', () => {
        const label = control.labels[0].querySelector('[data-label]').textContent;
        if (control.type === 'checkbox') {
          showPreviews = control === previews ? previews.checked : showPreviews;
          announce(label + (control.checked ? ' on.' : ' off.'));
        } else {
          announce(label + ' set to ' + control.selectedOptions[0].textContent + '.');
        }
      });
    }
    hello.addEventListener('change', () => {
      showHelloState();
      announce(previews.disabled ? 'Windows Hello hides message previews.' : 'Windows Hello lock off.');
    });
    showHelloState();
    for (const sender of senders) {
      sender.querySelector('button').addEventListener('click', () => {
        sender.hidden = true;
        showMutedState();
        announce('Conversation unmuted.');
      });
    }
    unmuteAll.addEventListener('click', () => {
      for (const sender of senders) sender.hidden = true;
      showMutedState();
      announce('All conversations unmuted.');
    });

    return () => {
      settings.forEach((control, index) => {
        if (control.type === 'checkbox') control.checked = initial[index];
        else control.selectedIndex = initial[index];
      });
      showPreviews = previews.checked;
      hello.selectedIndex = initialHello;
      showHelloState();
      for (const sender of senders) sender.hidden = false;
      empty.hidden = true;
      unmuteAll.disabled = false;
      settings[0].focus();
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

for (const row of document.querySelectorAll('[data-demo]')) {
  const find = (name) => row.querySelector('[data-' + name + ']');
  const status = find('status');
  const reset = find('reset');
  const restore = demos[row.dataset.demo](find, (message) => {
    status.textContent = message;
    reset.hidden = false;
  }, row);

  reset.addEventListener('click', () => {
    restore();
    reset.hidden = true;
    status.textContent = 'Demo reset.';
  });
  for (const element of row.querySelectorAll('[data-demo-static]')) element.hidden = true;
  for (const element of row.querySelectorAll('[data-demo-live]')) element.hidden = false;
}
