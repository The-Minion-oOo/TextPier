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
  const copy = document.querySelector('.copy');
  let resetCopyLabel;
  copy.addEventListener('click', () => {
    copy.textContent = about.about_copied;
    clearTimeout(resetCopyLabel);
    resetCopyLabel = setTimeout(() => {
      copy.textContent = about.about_copy_details;
    }, 2500);
  });
}
