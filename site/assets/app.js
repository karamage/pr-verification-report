(() => {
  // Interactive scenario tabs
  const tabs = Array.from(document.querySelectorAll('[role="tab"]'));
  tabs.forEach((tab) => {
    tab.addEventListener('click', () => {
      const targetId = tab.getAttribute('aria-controls');
      tabs.forEach((t) => {
        const active = t === tab;
        t.setAttribute('aria-selected', String(active));
        const panel = document.getElementById(t.getAttribute('aria-controls'));
        if (panel) panel.hidden = !active;
      });
      const activePanel = document.getElementById(targetId);
      if (activePanel) activePanel.hidden = false;
    });
  });

  // Copy-to-clipboard buttons
  document.querySelectorAll('[data-copy]').forEach((btn) => {
    btn.addEventListener('click', async () => {
      const text = btn.getAttribute('data-copy');
      const doneLabel = btn.getAttribute('data-copied') || 'Copied';
      const orig = btn.textContent;
      try {
        await navigator.clipboard.writeText(text);
        btn.textContent = doneLabel;
        setTimeout(() => {
          btn.textContent = orig;
        }, 1600);
      } catch {
        // Fallback ignored if clipboard API unavailable
      }
    });
  });
})();
