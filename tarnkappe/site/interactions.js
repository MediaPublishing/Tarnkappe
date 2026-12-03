const lightbox = document.querySelector('#lightbox');

if (typeof lightbox.showModal === 'function') {
  const preview = document.querySelector('#lightbox-image');
  let opener;
  for (const link of document.querySelectorAll('[data-shot]')) {
    link.setAttribute('aria-haspopup', 'dialog');
    link.addEventListener('click', (event) => {
      if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
      event.preventDefault();
      opener = link;
      preview.src = link.href;
      preview.alt = link.querySelector('img').alt;
      document.querySelector('#lightbox-title').textContent = link.dataset.shot;
      lightbox.showModal();
    });
  }
  lightbox.addEventListener('click', (event) => {
    if (event.target === lightbox) lightbox.close();
  });
  lightbox.addEventListener('close', () => opener?.focus());
}

for (const link of document.querySelectorAll('a[href^="#"]')) {
  const target = document.getElementById(link.getAttribute('href').slice(1));
  if (target?.tagName === 'DETAILS') {
    link.addEventListener('click', () => { target.open = true; });
  }
}
