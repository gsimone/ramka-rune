// L-LIVE: per-frame sampler injected into https://ramka.dev (PLAN §7.4 step 2, SPEC-ui UI-001 / UI-790).
//
// Installed with `page.addInitScript` (or pasted into DevTools for the manual iOS procedure). It is
// self-contained, has no dependencies and only reads the DOM. API:
//
//   __ramkaSampler.start({ animations: true })   begin a rAF loop + input/focus/scroll event log
//   __ramkaSampler.mark(label)                   add a marker event (scenario step boundaries)
//   __ramkaSampler.stop()                        stop and return { frames, events, keyframes }
//   __ramkaSampler.snapshot()                    one sample now (no loop)
//
// Every frame record: `{ t, raf, ...observables }` with `t = performance.now()` inside the rAF
// callback and `raf` the callback timestamp. Event records: `{ t: event.timeStamp, type, ... }`.
(() => {
  if (window.__ramkaSampler) return;

  const q = (s, root = document) => root.querySelector(s);
  const qa = (s, root = document) => Array.from(root.querySelectorAll(s));
  const num = (v) => {
    const n = parseFloat(v);
    return Number.isFinite(n) ? n : null;
  };
  const r4 = (v) => (v == null || !Number.isFinite(v) ? v : Math.round(v * 1e4) / 1e4);
  const rect = (el) => {
    if (!el) return null;
    const b = el.getBoundingClientRect();
    return [r4(b.x), r4(b.y), r4(b.width), r4(b.height)];
  };
  const matrix = (tf) => {
    if (!tf || tf === 'none') return null;
    try {
      const m = new DOMMatrixReadOnly(tf);
      return [r4(m.a), r4(m.b), r4(m.c), r4(m.d), r4(m.e), r4(m.f)];
    } catch {
      return tf;
    }
  };
  const describe = (el) => {
    if (!el || el === document.body || el === document.documentElement) return el ? el.tagName.toLowerCase() : null;
    const a = el.attributes;
    for (const n of [
      'data-ramka-close',
      'data-ramka-zoom-in',
      'data-ramka-zoom-out',
      'data-ramka-content',
      'data-ramka-previous',
      'data-ramka-next',
    ]) {
      if (a[n]) return n.slice(11);
    }
    if (a['data-ramka-thumbnail']) return `thumb-${el.getAttribute('data-index')}`;
    if (a['data-ramka-trigger']) return `trigger-${qa('[data-ramka-trigger]').indexOf(el)}`;
    const label = el.getAttribute('aria-label');
    return `${el.tagName.toLowerCase()}${label ? `[${label}]` : ''}`;
  };
  const opacity = (el) => (el ? r4(num(getComputedStyle(el).opacity)) : null);
  // Effective opacity of el inside its Content (product of computed opacities el … child of Content):
  // the demo hides chrome through wrapper elements (UI-621), not the control itself.
  const chainOpacity = (el, stop) => {
    if (!el) return null;
    let o = 1;
    for (let n = el; n && n !== stop && n !== document.documentElement; n = n.parentElement) o *= num(getComputedStyle(n).opacity) ?? 1;
    return r4(o);
  };

  function snapshot() {
    const cs = (el) => (el ? getComputedStyle(el) : null);
    const content = q('[data-ramka-content]');
    const slides = q('[data-ramka-slides]');
    const backdrop = q('[data-ramka-backdrop]');
    const html = document.documentElement;
    const activeItem = q('[data-ramka-item][data-active]');
    const wrapper = activeItem ? q('[data-ramka-zoom] > *', activeItem) : null;
    const host = activeItem ? q('[data-ramka-zoom]', activeItem) : null;
    const track = q('[data-ramka-thumbnail-strip-track]');
    const close = q('[data-ramka-close]');
    const zoomIn = q('[data-ramka-zoom-in]');
    const zoomOut = q('[data-ramka-zoom-out]');
    const caption = q('[data-ramka-caption]');
    const tooltip = q('[data-slot="tooltip-content"]') || q('[role="tooltip"]');
    const ae = document.activeElement;
    const s = {
      present: !!content,
      open: content ? content.hasAttribute('data-open') : null,
      closed: content ? content.hasAttribute('data-closed') : null,
      zoomed: content ? content.hasAttribute('data-zoomed') : null,
      zooming: content ? content.hasAttribute('data-zooming') : null,
      pulling: content ? content.hasAttribute('data-pulling') : null,
      pull_snapping: content ? content.hasAttribute('data-pull-snapping') : null,
      pull_dismissing: content ? content.hasAttribute('data-pull-dismissing') : null,
      active_index: slides ? num(slides.getAttribute('data-active-index')) : null,
      direction: slides ? slides.getAttribute('data-direction') : null,
      scroll_left: slides ? r4(slides.scrollLeft) : null,
      scroll_y: r4(window.scrollY),
      content_opacity: opacity(content),
      backdrop_opacity: opacity(backdrop),
      zoom: wrapper ? matrix(cs(wrapper).transform) : null,
      zoom_attr: host ? host.hasAttribute('data-zoom') : null,
      zoom_progress: content ? num(cs(content).getPropertyValue('--lightbox-zoom-progress')) : null,
      pull_progress: content ? num(cs(content).getPropertyValue('--lightbox-pull-progress')) : null,
      strip_track_x: track ? (matrix(cs(track).transform) || [1, 0, 0, 1, 0, 0])[4] : null,
      transition_phase: html.getAttribute('data-ramka-view-transition'),
      focus: describe(ae),
      focus_visible: ae && ae !== document.body ? ae.matches(':focus-visible') : false,
      close_opacity: opacity(close),
      chrome_opacity: chainOpacity(close, content),
      placard_opacity: chainOpacity(caption, content),
      strip_opacity: chainOpacity(track, content),
      close_scale: close ? cs(close).scale : null,
      close_bg: close ? cs(close).backgroundImage.slice(0, 80) : null,
      close_shadow: close ? cs(close).boxShadow.slice(0, 120) : null,
      zoom_in_disabled: zoomIn ? zoomIn.disabled : null,
      zoom_out_disabled: zoomOut ? zoomOut.disabled : null,
      caption: caption ? caption.textContent : null,
      caption_opacity: opacity(caption && caption.parentElement),
      page_overflow: html.style.overflow || null,
      // L-COMPARE: the active media's on-screen box (track scroll, zoom and pull transforms included).
      item_rect: activeItem ? rect(q('[data-ramka-media]', activeItem)) : null,
    };
    if (tooltip) {
      const t = cs(tooltip);
      s.tooltip = {
        text: tooltip.textContent,
        opacity: r4(num(t.opacity)),
        transform: t.transform === 'none' ? null : matrix(t.transform),
        scale: t.scale,
        translate: t.translate,
        rect: rect(tooltip),
        state: tooltip.getAttribute('data-open') != null ? 'open' : tooltip.getAttribute('data-closed') != null ? 'closed' : null,
        starting: tooltip.getAttribute('data-starting-style') != null,
        ending: tooltip.getAttribute('data-ending-style') != null,
      };
    }
    const trig = qa('[data-ramka-trigger]');
    const hidden = trig.findIndex((t) => num(getComputedStyle(t).opacity) < 1);
    s.trigger_hidden = hidden < 0 ? null : hidden;
    if (hidden >= 0) s.trigger_opacity = opacity(trig[hidden]);
    return s;
  }

  let running = false;
  let frames = [];
  let events = [];
  let keyframes = [];
  let seenAnims = new WeakSet();
  let opts = {};

  function sampleAnimations() {
    const out = [];
    let anims = [];
    try {
      anims = document.getAnimations();
    } catch {
      return out;
    }
    for (const a of anims) {
      const eff = a.effect;
      const pseudo = eff && eff.pseudoElement ? eff.pseudoElement : null;
      const target = eff && eff.target ? describe(eff.target) : null;
      const name = a.animationName || a.transitionProperty || a.id || '';
      out.push([pseudo || target, name, a.playState, a.currentTime == null ? null : r4(Number(a.currentTime))]);
      if (!seenAnims.has(a)) {
        seenAnims.add(a);
        let kf = null;
        let timing = null;
        try {
          kf = eff.getKeyframes();
          timing = eff.getTiming();
        } catch {}
        keyframes.push({ t: performance.now(), pseudo, target, name, kind: a.constructor.name, timing, keyframes: kf });
      }
    }
    return out;
  }

  function sampleMorph() {
    const html = document.documentElement;
    const out = {};
    for (const p of ['lightbox-morph', 'root']) {
      try {
        const g = getComputedStyle(html, `::view-transition-group(${p})`);
        if (g && g.width && g.width !== 'auto') {
          out[p] = {
            w: num(g.width),
            h: num(g.height),
            transform: matrix(g.transform),
            origin: g.transformOrigin,
            radius: g.borderRadius,
          };
        }
        const o = getComputedStyle(html, `::view-transition-old(${p})`);
        const n = getComputedStyle(html, `::view-transition-new(${p})`);
        if (o && o.opacity !== '') out[`${p}-old`] = r4(num(o.opacity));
        if (n && n.opacity !== '') out[`${p}-new`] = r4(num(n.opacity));
      } catch {}
    }
    return out;
  }

  function loop(raf) {
    if (!running) return;
    const rec = { t: r4(performance.now()), raf: r4(raf), ...snapshot() };
    if (opts.animations) {
      rec.anims = sampleAnimations();
      if (document.documentElement.hasAttribute('data-ramka-view-transition') || rec.anims.some((a) => a[0] && String(a[0]).startsWith('::view-transition'))) {
        rec.morph = sampleMorph();
      }
    }
    frames.push(rec);
    requestAnimationFrame(loop);
  }

  const evOpts = { capture: true, passive: true };
  function onEvent(e) {
    if (!running) return;
    // `pt`: when the page handled it (performance.now()); `tl`: the document timeline then (the last frame's
    // time between frames, the frame's own inside one) — which frame an input reached.
    const r = { t: r4(e.timeStamp), pt: r4(performance.now()), tl: document.timeline.currentTime == null ? null : r4(document.timeline.currentTime), type: e.type, target: describe(e.target) };
    if (e.type === 'wheel') {
      Object.assign(r, { dx: e.deltaX, dy: e.deltaY, mode: e.deltaMode, ctrl: e.ctrlKey, meta: e.metaKey, x: e.clientX, y: e.clientY });
    } else if (e.type.startsWith('touch')) {
      r.touches = Array.from(e.touches).map((t) => [t.identifier, r4(t.clientX), r4(t.clientY)]);
      r.changed = Array.from(e.changedTouches).map((t) => [t.identifier, r4(t.clientX), r4(t.clientY)]);
      r.cancelable = e.cancelable;
    } else if (e.type.startsWith('pointer') || e.type === 'click') {
      Object.assign(r, { id: e.pointerId, ptype: e.pointerType, x: r4(e.clientX), y: r4(e.clientY), buttons: e.buttons, detail: e.detail });
      // The device samples Chrome merged into this event (timeStamp, clientY).
      if (e.type === 'pointermove' && e.getCoalescedEvents) r.co = e.getCoalescedEvents().map((c) => [r4(c.timeStamp), r4(c.clientY)]);
    } else if (e.type.startsWith('key')) {
      Object.assign(r, { key: e.key, repeat: e.repeat });
    } else if (e.type === 'scroll' || e.type === 'scrollend') {
      const el = e.target === document ? document.scrollingElement : e.target;
      r.scroll_left = el ? r4(el.scrollLeft) : null;
      r.scroll_top = el ? r4(el.scrollTop) : null;
    } else if (e.type === 'focusin' || e.type === 'focusout') {
      r.related = describe(e.relatedTarget);
      r.focus_visible = e.type === 'focusin' && e.target.matches ? e.target.matches(':focus-visible') : null;
    }
    events.push(r);
  }
  const TYPES = [
    'wheel', 'touchstart', 'touchmove', 'touchend', 'touchcancel', 'pointerdown', 'pointermove', 'pointerup',
    'pointercancel', 'click', 'keydown', 'keyup', 'scroll', 'scrollend', 'focusin', 'focusout',
  ];
  for (const ty of TYPES) {
    window.addEventListener(ty, onEvent, evOpts);
  }
  // Main-thread work per frame (Long Animation Frames ≥ 50 ms only by spec; also every event's handler time
  // above): `loaf` events while running.
  try {
    new PerformanceObserver((l) => {
      if (!running) return;
      for (const en of l.getEntries()) events.push({ t: r4(en.startTime), type: 'loaf', duration: r4(en.duration), render_start: r4(en.renderStart), blocking: r4(en.blockingDuration) });
    }).observe({ type: 'long-animation-frame', buffered: false });
  } catch {}

  window.__ramkaSampler = {
    start(o = {}) {
      opts = o;
      frames = [];
      events = [];
      keyframes = [];
      seenAnims = new WeakSet();
      if (opts.animations) sampleAnimations();
      keyframes = [];
      running = true;
      requestAnimationFrame(loop);
      return performance.now();
    },
    mark(label) {
      events.push({ t: r4(performance.now()), type: 'mark', label });
    },
    stop() {
      running = false;
      return { frames, events, keyframes };
    },
    snapshot,
    describe,
    // L-COMPARE: every trigger's viewport rect (closed-page coordinate remap onto the port's tiles).
    triggers() {
      return qa('[data-ramka-trigger]').map(rect);
    },
    geometry() {
      // Slides scroll geometry (GES-101/104): fractional slide boxes relative to the scroll origin,
      // the browser's snap offsets (centre alignment) and ramka's integer offsetLeft/offsetWidth.
      const vp = q('[data-ramka-slides]');
      if (!vp) return null;
      const vr = vp.getBoundingClientRect();
      const slides = qa('[data-ramka-slide]', vp).map((s) => {
        const b = s.getBoundingClientRect();
        const left = b.left - vr.left + vp.scrollLeft;
        return { left: r4(left), width: r4(b.width), offset_left: s.offsetLeft, offset_width: s.offsetWidth, snap: r4(left + b.width / 2 - vp.clientWidth / 2) };
      });
      const pmax = vp.scrollWidth - vp.clientWidth;
      return { client_width: vp.clientWidth, client_height: vp.clientHeight, scroll_width: vp.scrollWidth, pmax, scroll_left: vp.scrollLeft, slides, snaps: slides.map((s) => Math.min(Math.max(s.snap, 0), pmax)) };
    },
  };
})();
