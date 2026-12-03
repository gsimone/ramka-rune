// O-ORACLE: minimal DOM/WAAPI fakes used to execute the reference TS (pose-controller, vt-input-guard)
// under Bun without a browser. Only the surfaces those modules touch are implemented:
// Element.animate + Animation.currentTime/onfinish/oncancel/cancel/commitStyles, requestAnimationFrame-free
// frame stepping, document event listeners, performance.now and setTimeout.
//
// Owner: O-ORACLE. Imported by gen.ts only.

type Listener = (event: any) => void;

// ---------------------------------------------------------------------------
// Pose controller scenario runner (L/pose-controller.ts)
// ---------------------------------------------------------------------------
export function runPoseScenario(sc: any, pc: any): { samples: any[]; style: string } {
  const clock = { now: 0 };
  let frameNumber = 0;
  const el: any = {
    style: { transform: "" },
    animate(keyframes: any[], options: any) {
      const anim: any = {
        currentTime: 0,
        startClock: clock.now,
        duration: options && typeof options.duration === "number" ? options.duration : 0,
        onfinish: null,
        oncancel: null,
        cancelled: false,
        finished: false,
        commitStyles() {},
        cancel() {
          this.cancelled = true;
          const cancel = this.oncancel;
          if (cancel) cancel();
        },
      };
      el.__anim = anim;
      return anim;
    },
  };
  const controller = new pc.PoseController(
    { zoom: sc.min_zoom, offsetX: 0, offsetY: 0 },
    { reducedMotion: sc.reduced_motion, defaultDiscreteDuration: 300 },
  );
  controller.attach(el);
  let commits = 0;
  let visuals = 0;
  controller.subscribeCommit(() => {
    commits += 1;
  });
  controller.subscribeVisual(() => {
    visuals += 1;
  });

  const toPose = (p: any) => ({ zoom: p.zoom, offsetX: p.offset_x, offsetY: p.offset_y });
  const samples: any[] = [];
  for (const op of sc.ops) {
    let outcome: any = null;
    switch (op.op) {
      case "settle":
        outcome = controller.settle({
          path: op.path.map(toPose),
          pathOffsets: op.path_offsets,
          to: toPose(op.to),
          durationMs: op.duration_ms,
          zoomChanges: op.zoom_changes,
        });
        break;
      case "discrete":
        outcome = controller.discrete({
          to: toPose(op.to),
          path: op.path ? op.path.map(toPose) : undefined,
          pathOffsets: op.path_offsets,
          duration: op.duration_ms,
        });
        break;
      case "frame": {
        clock.now = op.t;
        frameNumber += 1;
        const anim = el.__anim;
        const active = controller.getPhase() === "settling" || controller.getPhase() === "discrete";
        if (anim && active && !anim.finished) {
          anim.currentTime = op.t - anim.startClock;
          if (anim.currentTime >= anim.duration) {
            const kind = controller.getPhase() === "settling" ? "settle" : "discrete";
            anim.finished = true;
            const finish = anim.onfinish;
            if (finish) finish();
            outcome = kind;
          }
        }
        break;
      }
      case "begin_tracking":
        outcome = controller.beginTracking();
        break;
      case "end_tracking":
        controller.endTracking({ commit: op.commit });
        break;
      case "set_pose":
        controller.setPose(toPose(op.pose));
        break;
      case "replace_pose":
        controller.replacePose(toPose(op.pose));
        break;
      case "catch":
        outcome = controller.catch();
        break;
      case "cancel":
        outcome = controller.cancel();
        break;
      case "commit_snapshot":
        controller.commitSnapshot();
        break;
      default:
        throw new Error("unknown pose op " + op.op);
    }
    const liveZoom = controller.getLiveAnimatedZoom();
    const velocity = controller.getLiveZoomVelocity();
    const poseNow = controller.getPose();
    samples.push({
      phase: controller.getPhase(),
      pose: { zoom: poseNow.zoom, offset_x: poseNow.offsetX, offset_y: poseNow.offsetY },
      zoom: poseNow.zoom,
      live_zoom: liveZoom,
      live_velocity: velocity,
      animates_zoom: controller.getAnimatesZoom(),
      settling: controller.isSettling(),
      discrete: controller.isDiscreteAnimating(),
      notify: { committed: commits > 0, visual: visuals > 0 },
      outcome: outcome && typeof outcome === "object" ? { zoom: outcome.zoom, offset_x: outcome.offsetX, offset_y: outcome.offsetY } : outcome ?? null,
    });
    commits = 0;
    visuals = 0;
  }
  return { samples, style: el.style.transform };
}

// ---------------------------------------------------------------------------
// Input guard scenario runner (L/vt-input-guard.ts)
// ---------------------------------------------------------------------------
export function runGuardScenario(sc: any, guardMod: any): { samples: any[] } {
  const clock = { now: 0 };
  const listeners = new Map<string, Listener[]>();
  const timers = new Map<number, { fn: () => void; due: number }>();
  let nextTimerId = 1;
  const docElement: any = { style: { overscrollBehaviorX: "" } };
  const otherNode: any = { tag: "content" };
  const documentFake: any = {
    documentElement: docElement,
    addEventListener(type: string, fn: Listener) {
      const list = listeners.get(type) ?? [];
      list.push(fn);
      listeners.set(type, list);
    },
    removeEventListener(type: string, fn: Listener) {
      const list = listeners.get(type) ?? [];
      listeners.set(type, list.filter((l) => l !== fn));
    },
  };

  const prevDocument = (globalThis as any).document;
  const prevPerformance = (globalThis as any).performance;
  const prevSetTimeout = (globalThis as any).setTimeout;
  const prevClearTimeout = (globalThis as any).clearTimeout;
  (globalThis as any).document = documentFake;
  Object.defineProperty(globalThis, "performance", { value: { now: () => clock.now }, configurable: true });
  (globalThis as any).setTimeout = (fn: () => void, delay: number) => {
    const id = nextTimerId++;
    timers.set(id, { fn, due: clock.now + delay });
    return id;
  };
  (globalThis as any).clearTimeout = (id: number) => {
    timers.delete(id);
  };

  const dispatch = (type: string, event: any): void => {
    for (const fn of [...(listeners.get(type) ?? [])]) fn(event);
  };
  const makeEvent = (kind: string): any => {
    const ev: any = {
      kind,
      cancelable: true,
      defaultPrevented: false,
      propagationStopped: false,
      touches: { length: 0 },
      target: docElement,
      preventDefault() {
        this.defaultPrevented = true;
      },
      stopPropagation() {
        this.propagationStopped = true;
      },
    };
    return ev;
  };
  const runDueTimers = (): void => {
    for (;;) {
      let dueId: number | null = null;
      let due = Infinity;
      for (const [id, t] of timers) {
        if (t.due <= clock.now && t.due < due) {
          due = t.due;
          dueId = id;
        }
      }
      if (dueId === null) break;
      const t = timers.get(dueId)!;
      timers.delete(dueId);
      t.fn();
    }
  };
  const nextDeadline = (): number | null => {
    let due = Infinity;
    for (const t of timers.values()) if (t.due < due) due = t.due;
    return due === Infinity ? null : due;
  };

  const holds: Array<() => void> = [];
  const samples: any[] = [];
  const last = { wheelVerdict: null as string | null, touchMoveSwallowed: null as boolean | null };
  try {
    for (const op of sc.ops) {
      last.wheelVerdict = null;
      last.touchMoveSwallowed = null;
      switch (op.op) {
        case "acquire":
          clock.now = op.now;
          holds.push(guardMod.acquireVtInputGuard(op.morph));
          break;
        case "release":
          holds[op.hold]();
          break;
        case "touch_start":
          dispatch("touchstart", makeEvent("touchstart"));
          break;
        case "touch_move": {
          const ev = makeEvent("touchmove");
          dispatch("touchmove", ev);
          last.touchMoveSwallowed = ev.defaultPrevented;
          break;
        }
        case "touch_settled": {
          const ev = makeEvent("touchend");
          ev.touches.length = op.touches;
          dispatch("touchend", ev);
          break;
        }
        case "wheel": {
          clock.now = op.t;
          const ev = makeEvent("wheel");
          ev.timeStamp = op.t;
          ev.target = op.targets_root ? docElement : otherNode;
          dispatch("wheel", ev);
          last.wheelVerdict = ev.defaultPrevented ? "swallow" : "pass";
          break;
        }
        case "timers":
          clock.now = op.now;
          runDueTimers();
          break;
        case "reset":
          guardMod.resetVtInputGuardForTesting();
          break;
        case "sample":
          break;
        default:
          throw new Error("unknown guard op " + op.op);
      }
      samples.push({
        attached: listeners.get("wheel")?.length ? true : false,
        next_deadline: nextDeadline(),
        wheel_verdict: last.wheelVerdict,
        touch_move_swallowed: last.touchMoveSwallowed,
      });
    }
  } finally {
    (globalThis as any).document = prevDocument;
    Object.defineProperty(globalThis, "performance", { value: prevPerformance, configurable: true });
    (globalThis as any).setTimeout = prevSetTimeout;
    (globalThis as any).clearTimeout = prevClearTimeout;
  }
  return { samples };
}

// ---------------------------------------------------------------------------
// Zoom session scenario runner (L/zoom-session.ts)
// ---------------------------------------------------------------------------
export function runZoomScenario(sc: any, pc: any, zoomMod: any, gm: any): { samples: any[] } {
  const clock = { now: 0 };
  const el: any = {
    style: { transform: "" },
    animate(keyframes: any[], options: any) {
      const anim: any = {
        currentTime: 0,
        startClock: clock.now,
        duration: options && typeof options.duration === "number" ? options.duration : 0,
        onfinish: null,
        oncancel: null,
        finished: false,
        commitStyles() {},
        cancel() {
          const cancel = this.oncancel;
          if (cancel) cancel();
        },
      };
      el.__anim = anim;
      return anim;
    },
  };
  const controller = new pc.PoseController(
    { zoom: sc.min_zoom, offsetX: 0, offsetY: 0 },
    { reducedMotion: sc.reduced_motion, defaultDiscreteDuration: 300 },
  );
  controller.attach(el);
  const layout = sc.layout
    ? {
        stage: sc.layout.stage,
        viewport: sc.layout.viewport,
        contentW: sc.layout.content_width,
        contentH: sc.layout.content_height,
      }
    : null;
  const deps = {
    controller,
    measureStageLayout: () => layout,
    measurePanGeometry: (z: number) => {
      if (!layout) return null;
      return {
        ...layout,
        x: gm.panOffsetRange(layout.contentW, z, layout.viewport.left, layout.viewport.right, layout.stage.left + layout.stage.width / 2, sc.min_zoom),
        y: gm.panOffsetRange(layout.contentH, z, layout.viewport.top, layout.viewport.bottom, layout.stage.top + layout.stage.height / 2, sc.min_zoom),
      };
    },
    clampOffsets: (x: number, y: number, z: number) => {
      if (!layout) return { x: 0, y: 0 };
      const xr = gm.panOffsetRange(layout.contentW, z, layout.viewport.left, layout.viewport.right, layout.stage.left + layout.stage.width / 2, sc.min_zoom);
      const yr = gm.panOffsetRange(layout.contentH, z, layout.viewport.top, layout.viewport.bottom, layout.stage.top + layout.stage.height / 2, sc.min_zoom);
      return { x: gm.clamp(x, xr.min, xr.max), y: gm.clamp(y, yr.min, yr.max) };
    },
    minZoom: sc.min_zoom,
    maxZoom: sc.max_zoom,
    zoomStep: sc.zoom_step,
    reducedMotion: sc.reduced_motion,
    isDragging: () => false,
    setDraggingUi: () => {},
    invalidateLayoutCache: () => {},
  };
  const session = zoomMod.createZoomSession(() => deps);

  const toPose = (p: any) => ({ zoom: p.zoom, offsetX: p.offset_x, offsetY: p.offset_y });
  const samples: any[] = [];
  for (const op of sc.ops) {
    switch (op.op) {
      case "zoom_in":
        session.zoomIn();
        break;
      case "zoom_out":
        session.zoomOut();
        break;
      case "change_zoom":
        session.actions.changeZoom(op.target, op.rapid);
        break;
      case "set_dragging":
        session.actions.setDragging(op.value);
        break;
      case "change_offsets":
        session.actions.changeOffsets(op.dx, op.dy, op.overscroll, op.overflow_axes_only);
        break;
      case "apply_pinch_pan":
        session.actions.applyPinchPan(
          op.target,
          { zoom: op.origin.zoom, offsetX: op.origin.offset_x, offsetY: op.origin.offset_y, cx: op.origin.cx, cy: op.origin.cy },
          op.centroid,
          op.overflow_axes_only,
        );
        break;
      case "replace_pose":
        controller.replacePose(toPose(op.pose));
        break;
      case "pan_by":
        session.panStep(op.dx, op.dy);
        break;
      case "reset":
        session.reset(op.rapid);
        break;
      case "frame": {
        clock.now = op.t;
        const anim = el.__anim;
        const active = controller.getPhase() === "settling" || controller.getPhase() === "discrete";
        if (anim && active && !anim.finished) {
          anim.currentTime = op.t - anim.startClock;
          if (anim.currentTime >= anim.duration) {
            anim.finished = true;
            const finish = anim.onfinish;
            if (finish) finish();
          }
        }
        break;
      }
      case "sample":
        break;
      default:
        throw new Error("unknown zoom op " + op.op);
    }
    const p = controller.getPose();
    samples.push({
      phase: controller.getPhase(),
      pose: { zoom: p.zoom, offset_x: p.offsetX, offset_y: p.offsetY },
      zoom: p.zoom,
      live_zoom: controller.getLiveAnimatedZoom(),
      discrete: controller.isDiscreteAnimating(),
      settling: controller.isSettling(),
    });
  }
  return { samples };
}
