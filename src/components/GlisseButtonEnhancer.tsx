import { useEffect } from 'react';

const ENHANCE_SELECTOR = [
  'button.btn',
  'button.icon-btn',
  'button.action-btn',
  'button.toolbar-btn',
  'button.filter-tab',
  'button.quick-action-btn',
  'button.side-nav-more-manage',
  'button.stat-card-button',
  'button.credit-item',
  'button.header-action-btn',
  'button.announcement-trigger-btn',
  'button.card-footer-action',
  'a.btn',
].join(',');

function ensureClass(el: HTMLElement, token: string, shouldHave: boolean): boolean {
  const has = el.classList.contains(token);
  if (shouldHave && !has) {
    el.classList.add(token);
    return true;
  }
  if (!shouldHave && has) {
    el.classList.remove(token);
    return true;
  }
  return false;
}

function classifyElement(el: HTMLElement): void {
  if (el.classList.contains('lg-button') || el.classList.contains('lg-switch')) {
    return;
  }
  ensureClass(el, 'ryb-glisse-btn', true);
  ensureClass(el, 'ryb-glisse-primary', el.classList.contains('btn-primary'));
  ensureClass(el, 'ryb-glisse-danger', el.classList.contains('btn-danger'));
  ensureClass(el, 'ryb-glisse-ghost', el.classList.contains('btn-ghost'));
  ensureClass(
    el,
    'ryb-glisse-icon',
    el.classList.contains('icon-only') || el.classList.contains('icon-btn'),
  );
}

function scanSubtree(root: ParentNode): void {
  if (root instanceof HTMLElement && root.matches(ENHANCE_SELECTOR)) {
    classifyElement(root);
  }
  const nodes = root.querySelectorAll<HTMLElement>(ENHANCE_SELECTOR);
  for (let i = 0; i < nodes.length; i += 1) {
    classifyElement(nodes[i]);
  }
}

/**
 * Brings Glisse Liquid Glass specular rim lighting, pointer-tracking sheen,
 * and tactile spring press physics to all legacy buttons across the app
 * using a single document-level event delegate (zero per-button listeners).
 */
export function GlisseButtonEnhancer() {
  useEffect(() => {
    scanSubtree(document.body);

    let rafId = 0;
    const pendingSubtrees = new Set<ParentNode>();
    const pendingElements = new Set<HTMLElement>();

    const flush = () => {
      rafId = 0;
      const subtrees = Array.from(pendingSubtrees);
      const elements = Array.from(pendingElements);
      pendingSubtrees.clear();
      pendingElements.clear();

      for (let i = 0; i < subtrees.length; i += 1) {
        const node = subtrees[i];
        if (node.isConnected) {
          scanSubtree(node);
        }
      }
      for (let i = 0; i < elements.length; i += 1) {
        const el = elements[i];
        if (el.isConnected && el.matches(ENHANCE_SELECTOR)) {
          classifyElement(el);
        }
      }
      // Discard any self-induced class mutation records triggered during flush.
      observer.takeRecords();
    };

    const observer = new MutationObserver((records) => {
      for (let i = 0; i < records.length; i += 1) {
        const record = records[i];
        if (record.type === 'childList') {
          for (let j = 0; j < record.addedNodes.length; j += 1) {
            const added = record.addedNodes[j];
            if (added instanceof HTMLElement) {
              pendingSubtrees.add(added);
            }
          }
        } else if (record.type === 'attributes' && record.target instanceof HTMLElement) {
          if (record.target.matches(ENHANCE_SELECTOR)) {
            pendingElements.add(record.target);
          }
        }
      }
      if ((pendingSubtrees.size > 0 || pendingElements.size > 0) && rafId === 0) {
        rafId = window.requestAnimationFrame(flush);
      }
    });

    observer.observe(document.body, {
      childList: true,
      subtree: true,
      attributes: true,
      attributeFilter: ['class'],
    });
    observer.takeRecords();

    let activeEl: HTMLElement | null = null;
    let activePointerId: number | null = null;

    const updateGlowCoords = (el: HTMLElement, clientX: number, clientY: number) => {
      const rect = el.getBoundingClientRect();
      if (rect.width <= 0 || rect.height <= 0) return;
      const x = ((clientX - rect.left) / rect.width) * 100;
      const y = ((clientY - rect.top) / rect.height) * 100;
      el.style.setProperty('--lg-x', `${x.toFixed(1)}%`);
      el.style.setProperty('--lg-y', `${y.toFixed(1)}%`);
    };

    const clearPressed = () => {
      if (activeEl) {
        delete activeEl.dataset.rybPressed;
        activeEl = null;
      }
      activePointerId = null;
    };

    const onPointerDown = (event: PointerEvent) => {
      if (!event.isPrimary || event.button !== 0) return;
      const target = event.target instanceof Element
        ? event.target.closest<HTMLElement>('.ryb-glisse-btn')
        : null;
      if (!target || target.matches(':disabled, [aria-disabled="true"]')) return;
      activeEl = target;
      activePointerId = event.pointerId;
      target.dataset.rybPressed = '';
      updateGlowCoords(target, event.clientX, event.clientY);
    };

    const onPointerMove = (event: PointerEvent) => {
      if (!activeEl || event.pointerId !== activePointerId) return;
      updateGlowCoords(activeEl, event.clientX, event.clientY);
    };

    const onPointerEnd = (event: PointerEvent) => {
      if (event.pointerId !== activePointerId) return;
      clearPressed();
    };

    document.addEventListener('pointerdown', onPointerDown, true);
    document.addEventListener('pointermove', onPointerMove, true);
    document.addEventListener('pointerup', onPointerEnd, true);
    document.addEventListener('pointercancel', onPointerEnd, true);
    window.addEventListener('blur', clearPressed);

    return () => {
      if (rafId !== 0) {
        window.cancelAnimationFrame(rafId);
      }
      observer.disconnect();
      clearPressed();
      document.removeEventListener('pointerdown', onPointerDown, true);
      document.removeEventListener('pointermove', onPointerMove, true);
      document.removeEventListener('pointerup', onPointerEnd, true);
      document.removeEventListener('pointercancel', onPointerEnd, true);
      window.removeEventListener('blur', clearPressed);
    };
  }, []);

  return null;
}
