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
// editor and the viewer draw on a canvas, which a replay of the page alone
// shows empty, so there the canvas is recorded too, a few frames a second,
// and texts are not masked: the replay shows the program as the person saw
// it. One visit in ten is recorded, and every visit that hits an error.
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
   * Records the editor's canvas in the replay. A WebGPU canvas holds its
   * picture only until the task that drew it ends, so the integration's own
   * timer would copy blank frames: each frame is copied instead right after
   * the program draws it, in the same animation frame, at most a few times a
   * second and only while a replay is recording. The integration is loaded
   * from this site (cdnBaseUrl), checked against its hash at build time.
   */
  function recordCanvas() {
    var FRAME_MS = 250;
    var last = 0;
    var canvas = null;
    window.Sentry.lazyLoadIntegration('replayCanvasIntegration')
      .then(function (make) {
        var integration = make({ enableManualSnapshot: true, quality: 'medium' });
        window.Sentry.addIntegration(integration);
        var frame = window.requestAnimationFrame.bind(window);
        window.requestAnimationFrame = function (draw) {
          return frame(function (time) {
            draw(time);
            var now = performance.now();
            if (now - last < FRAME_MS) return;
            var replay = window.Sentry.getReplay && window.Sentry.getReplay();
            if (!replay || !replay.getReplayId()) return;
            canvas = canvas && canvas.isConnected ? canvas : document.querySelector('canvas');
            if (!canvas) return;
            last = now;
            integration.snapshot(canvas, { skipRequestAnimationFrame: true });
          });
        };
      })
      .catch(function () {});
  }
  var host = location.hostname;
  if (!window.Sentry || (host !== '3dneweraai.com' && !/\.3dneweraai\.com$/.test(host))) return;
  var path = location.pathname;
  var surface = /^\/app\//.test(path) ? 'editor' : /^\/viewer\//.test(path) ? 'viewer' : 'site';
  var privateText = surface !== 'site';
  // The viewer opens a project from a link (`?project=<signed URL>`), and a
  // signed URL is a credential: no query string is ever recorded, and a page
  // opened with one is never replayed.
  var carriesALink = location.search.length > 1;
  var pt = /^pt\b/i.test(navigator.language || '');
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
    integrations: [
      window.Sentry.browserTracingIntegration(),
      window.Sentry.replayIntegration({
        maskAllText: false,
        maskAllInputs: true,
        blockAllMedia: false,
      }),
    ].concat(
      privateText
        ? [
            window.Sentry.feedbackIntegration({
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
    beforeSend: withoutQuery,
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
  if (privateText && window.Sentry.lazyLoadIntegration) recordCanvas();
  // Feedback is sent without passing through beforeSend: cut its URLs here.
  var client = window.Sentry.getClient && window.Sentry.getClient();
  if (client && client.on) {
    client.on('beforeSendFeedback', function (event) {
      var feedback = event.contexts && event.contexts.feedback;
      if (feedback && typeof feedback.url === 'string') feedback.url = feedback.url.split('?')[0];
      withoutQuery(event);
    });
  }
})();
