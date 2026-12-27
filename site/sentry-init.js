// Errors, page timings and session replays from the site, the browser editor
// (/app/) and the viewer (/viewer/), sent to the same Sentry project as the
// desktop app's crash reports.
//
// Everything goes through /ping/sentry on this same site, which signs the
// envelope with the project's DSN (functions/ping/sentry.js): the page holds
// no key, the visitor's browser talks to nobody but this site, and their IP
// address never reaches Sentry. The SDK itself is served from here too
// (scripts/site-build.sh fetches it at a pinned version and checks its hash).
//
// Replays record what happened on the page: every form field is masked. The
// editor draws on a canvas, which a replay of the page alone shows empty, so
// there the canvas is recorded too, a few frames a second; the viewer's 3D
// view is an image it keeps as a data URL, which the replay holds. In both,
// texts are not masked: the replay shows the program as the person saw it. One visit in ten is recorded, and every visit that hits an error.
// Copies of the site served from elsewhere — a local build, the end-to-end
// checks — report nothing.
//
// The editor and the viewer also show a small "report a problem" button: what
// the person writes goes to Sentry's user feedback, with the replay of what
// led to it, and a screenshot only if they choose to attach one.
(function () {
  'use strict';
  /** An event with every URL it names cut at the query string. */
  function withoutQuery(event) {
    if (event.request && typeof event.request.url === 'string') {
      event.request.url = event.request.url.split('?')[0];
      delete event.request.query_string;
    }
    if (typeof event.transaction === 'string') event.transaction = event.transaction.split('?')[0];
    return event;
  }
  /**
   * Copies the editor's canvas into the replay. A WebGPU canvas holds its
   * picture only until the task that drew it ends, so the integration's own
   * timer would copy blank frames: a frame is copied right after the program
   * paints it, in the same animation frame, at most four times a second and
   * only while a replay records. Animation frames that paint nothing are
   * skipped, and so are frames that show a credential (the editor sets
   * `data-replay-private` on <body> while the MCP address is on screen).
   */
  function copyFrames(integration) {
    var FRAME_MS = 250;
    var last = 0;
    var painted = false;
    var canvas = null;
    function paints(proto, names) {
      if (!proto) return;
      names.forEach(function (name) {
        var original = proto[name];
        if (typeof original !== 'function') return;
        proto[name] = function () {
          painted = true;
          return original.apply(this, arguments);
        };
      });
    }
    paints(window.GPUQueue && window.GPUQueue.prototype, ['submit']);
    paints(window.WebGL2RenderingContext && window.WebGL2RenderingContext.prototype, ['drawElements', 'drawArrays']);
    paints(window.WebGLRenderingContext && window.WebGLRenderingContext.prototype, ['drawElements', 'drawArrays']);
    var frame = window.requestAnimationFrame.bind(window);
    window.requestAnimationFrame = function (draw) {
      return frame(function (time) {
        painted = false;
        draw(time);
        if (!painted) return;
        var now = performance.now();
        if (now - last < FRAME_MS) return;
        if (document.body && document.body.hasAttribute('data-replay-private')) return;
        var replay = window.Sentry.getReplay && window.Sentry.getReplay();
        if (!replay || !replay.getReplayId()) return;
        canvas = canvas && canvas.isConnected ? canvas : document.querySelector('canvas');
        if (!canvas) return;
        last = now;
        integration.snapshot(canvas, { skipRequestAnimationFrame: true });
      });
    };
  }
  /**
   * The canvas piece, from this site at the SDK's version (scripts/site-build.sh
   * checks its hash). Replay reads it once, while Sentry starts, so it is
   * loaded first; without it the page's replay still runs.
   */
  function withCanvas(start) {
    var version = window.Sentry.SDK_VERSION;
    if (!version) return start(null);
    var script = document.createElement('script');
    script.src = '/' + version + '/replay-canvas.min.js';
    script.onload = function () {
      start(window.Sentry.replayCanvasIntegration ? window.Sentry.replayCanvasIntegration({ enableManualSnapshot: true, quality: 'medium' }) : null);
    };
    script.onerror = function () {
      start(null);
    };
    document.head.appendChild(script);
  }
  /**
   * The wasm trap a Rust panic ends in. The editor reports the panic itself,
   * with its message, and marks the page (`window.__neweraPanicked`) once
   * Sentry took that report; the one trap after it says only "unreachable"
   * and is not sent again. The mark is used up by that trap, so a later one
   * is reported.
   */
  function isTrapAfterPanic(event) {
    if (!window.__neweraPanicked) return false;
    var values = (event.exception && event.exception.values) || [];
    var trap = values.some(function (value) {
      return value.type === 'RuntimeError' && /unreachable/i.test(value.value || '');
    });
    if (trap) window.__neweraPanicked = false;
    return trap;
  }
  var EXTENSION = /(chrome|moz|safari(-web)?|ms-browser)-extension:\/\//;
  /**
   * An error a browser extension raised in the page: a crypto wallet whose
   * provider "is disconnected from all chains", rejecting a promise of its
   * own. Nothing of ours ran, and nothing here can fix it. Known by its
   * stack: every frame, or the rejected object's own stack, is the
   * extension's.
   */
  function fromAnExtension(event) {
    var values = (event.exception && event.exception.values) || [];
    var frames = [];
    values.forEach(function (value) {
      ((value.stacktrace && value.stacktrace.frames) || []).forEach(function (frame) {
        frames.push(frame.abs_path || frame.filename || '');
      });
    });
    if (frames.length) {
      return frames.every(function (name) {
        return EXTENSION.test(name);
      });
    }
    // A rejected object's own stack: every frame line must be an extension's,
    // so a stack that also passes through this site's code is still sent.
    var thrown = event.extra && event.extra.__serialized__;
    if (!thrown || typeof thrown.stack !== 'string') return false;
    var lines = thrown.stack.split('\n').filter(function (line) {
      return /^\s*at\s|@/.test(line);
    });
    return (
      lines.length > 0 &&
      lines.every(function (line) {
        return EXTENSION.test(line);
      })
    );
  }
  var LINK_SCANNER = /^Non-Error promise rejection captured with value: Object Not Found Matching Id:\d+, MethodName:\w+, ParamCount:\d+/;
  /**
   * The rejection a mail link scanner leaves behind (Microsoft's Safe Links
   * opening the site from a message, "Object Not Found Matching Id:3,
   * MethodName:update, ParamCount:4"): its own script calling into a page
   * that never registered those objects. No person was on the page and none
   * of our code ran.
   */
  function fromALinkScanner(event) {
    var values = (event.exception && event.exception.values) || [];
    return values.some(function (value) {
      return LINK_SCANNER.test(value.value || '');
    });
  }
  /** What every event goes through before it is sent. */
  function beforeSend(event) {
    if (isTrapAfterPanic(event) || fromAnExtension(event) || fromALinkScanner(event)) return null;
    return withoutQuery(event);
  }
  /**
   * Session replay, unless the page has one already: an extension that
   * brings its own Sentry into the page, or this script run twice, made
   * `replayIntegration` throw ("Multiple Sentry Session Replay instances are
   * not supported") and the page's errors went unreported. Then the page
   * starts without a replay of its own.
   */
  function replay() {
    try {
      return [
        window.Sentry.replayIntegration({
          maskAllText: false,
          maskAllInputs: true,
          // body[data-mcp] holds the MCP address, which works as a credential.
          maskAttributes: ['title', 'placeholder', 'aria-label', 'data-mcp'],
          blockAllMedia: false,
        }),
      ];
    } catch (error) {
      return [];
    }
  }
  var host = location.hostname;
  if (!window.Sentry || (host !== '3dneweraai.com' && !/\.3dneweraai\.com$/.test(host))) return;
  // Once per page, however many times the script is loaded.
  if (window.__neweraSentryStarted) return;
  window.__neweraSentryStarted = true;
  var path = location.pathname;
  var surface = /^\/app\//.test(path) ? 'editor' : /^\/viewer\//.test(path) ? 'viewer' : 'site';
  var privateText = surface !== 'site';
  // The viewer opens a project from a link (`?project=<signed URL>`), and a
  // signed URL is a credential: no query string is ever recorded, and a page
  // opened with one is never replayed.
  var carriesALink = location.search.length > 1;
  var pt = /^pt\b/i.test(navigator.language || '');
  if (privateText) withCanvas(start);
  else start(null);
  function start(canvasIntegration) {
    window.Sentry.init({
      // A placeholder: /ping/sentry takes it out and signs with the real one.
      dsn: 'https://tunnel@3dneweraai.com/0',
      tunnel: '/ping/sentry',
      // The pieces the SDK loads later (the feedback form) come from this site
      // too, never from Sentry's CDN.
      cdnBaseUrl: location.origin,
      release: 'newera-web@__RELEASE__',
      environment: 'production',
      sendDefaultPii: false,
      dataCollection: { urlQueryParams: false },
      integrations: [window.Sentry.browserTracingIntegration()].concat(
        replay(),
        canvasIntegration ? [canvasIntegration] : [],
        privateText
          ? [
              window.Sentry.feedbackIntegration({
                // In the editor the floating button sat over the assistant's
                // chat, where people type: there the form opens from
                // Help → Report a problem (neweraReportProblem, below). The
                // viewer has no menu and no chat, so it keeps the button.
                autoInject: surface !== 'editor',
                colorScheme: 'system',
                showBranding: false,
                showName: false,
                showEmail: true,
                isEmailRequired: false,
                enableScreenshot: true,
                triggerLabel: pt ? 'Relatar problema' : 'Report a problem',
                formTitle: pt ? 'Relatar um problema' : 'Report a problem',
                messageLabel: pt ? 'O que aconteceu?' : 'What happened?',
                messagePlaceholder: pt
                  ? 'O que você fez, o que esperava e o que viu.'
                  : 'What you did, what you expected and what you saw.',
                emailLabel: pt ? 'E-mail (opcional, para respondermos)' : 'Email (optional, so we can reply)',
                submitButtonLabel: pt ? 'Enviar' : 'Send',
                cancelButtonLabel: pt ? 'Cancelar' : 'Cancel',
                addScreenshotButtonLabel: pt ? 'Anexar captura da tela' : 'Attach a screenshot',
                removeScreenshotButtonLabel: pt ? 'Remover captura' : 'Remove screenshot',
                successMessageText: pt ? 'Obrigado! Recebemos o relato.' : 'Thank you! We got your report.',
              }),
            ]
          : []
      ),
      tracesSampleRate: 1.0,
      replaysSessionSampleRate: carriesALink ? 0 : 0.1,
      replaysOnErrorSampleRate: carriesALink ? 0 : 1.0,
      beforeSend: beforeSend,
      beforeSendTransaction: withoutQuery,
      beforeBreadcrumb: function (crumb) {
        if (crumb.data) {
          ['url', 'from', 'to'].forEach(function (key) {
            if (typeof crumb.data[key] === 'string') crumb.data[key] = crumb.data[key].split('?')[0];
          });
        }
        return crumb;
      },
      initialScope: { tags: { surface: surface } },
    });
    if (canvasIntegration) copyFrames(canvasIntegration);
    // The editor's Help menu calls this to open the feedback form.
    window.neweraReportProblem = function () {
      var feedback = window.Sentry.getFeedback && window.Sentry.getFeedback();
      if (!feedback) return;
      feedback.createForm().then(function (form) {
        form.appendToDom();
        form.open();
      });
    };
    // Feedback is sent without passing through beforeSend: cut its URLs here.
    var client = window.Sentry.getClient && window.Sentry.getClient();
    if (client && client.on) {
      client.on('beforeSendFeedback', function (event) {
        var feedback = event.contexts && event.contexts.feedback;
        if (feedback && typeof feedback.url === 'string') feedback.url = feedback.url.split('?')[0];
        withoutQuery(event);
      });
    }
  }
})();
