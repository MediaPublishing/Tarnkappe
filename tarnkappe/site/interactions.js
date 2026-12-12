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

if (navigator.clipboard?.writeText) {
  for (const button of document.querySelectorAll('[data-copy]')) {
    const source = document.getElementById(button.dataset.copy);
    const status = document.getElementById(button.dataset.copyStatus);
    button.hidden = false;
    button.addEventListener('click', async () => {
      try {
        await navigator.clipboard.writeText(source.textContent.trim());
        status.textContent = 'Kopiert.';
      } catch {
        status.textContent = 'Text markieren und manuell kopieren.';
      }
    });
  }
}

for (const link of document.querySelectorAll('a[href^="#"]')) {
  const target = document.getElementById(link.getAttribute('href').slice(1));
  if (target?.tagName === 'DETAILS') {
    link.addEventListener('click', () => { target.open = true; });
  }
}

// Pages liefert die kurze MP4 mitunter auch bei Range-Anfragen vollständig.
// Eine lokale Blob-URL unterstützt dann Sprünge zu allen vier Schritten.
const demo = document.querySelector('video.demo');
if (demo && !navigator.connection?.saveData) {
  const file = demo.src;
  fetch(file).then(async response => {
    if (!response.ok) return;
    const blob = await response.blob();
    if (!demo.paused || demo.currentTime || !blob.size) return;
    const url = URL.createObjectURL(blob);
    demo.addEventListener('error', () => {
      URL.revokeObjectURL(url);
      demo.src = file;
    }, { once: true });
    demo.src = url;
  }).catch(() => {
    // Die ursprüngliche URL bleibt auch ohne Vorladen und ohne JavaScript nutzbar.
  });
}
