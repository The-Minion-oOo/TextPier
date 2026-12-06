'use strict';

const about = window.textPierAbout;
if (about) {
  document.documentElement.lang = about.language;
  document.title = about.about;
  for (const element of document.querySelectorAll('[data-text]')) {
    element.textContent = about[element.dataset.text] ?? '';
  }
  document.querySelector('#release-notes').href = about.release_url;
  document.querySelector('#update-action').hidden = !about.update_action;
}
