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
// Replays record what happened on the page, not a video: every field is
// masked, and in the editor and the viewer every text too, so a plan's room
// names and notes never leave the browser. One visit in ten is recorded, and
// every visit that hits an error. Copies of the site served from elsewhere — a
// local build, the end-to-end checks — report nothing.
//
// The editor and the viewer also show a small "report a problem" button: what
// the person writes goes to Sentry's user feedback, with the replay of what
// led to it, and a screenshot only if they choose to attach one.
(function () {
  'use strict';
  var host = location.hostname;
  if (!window.Sentry || (host !== '3dneweraai.com' && !/\.3dneweraai\.com$/.test(host))) return;
  var path = location.pathname;
  var surface = /^\/app\//.test(path) ? 'editor' : /^\/viewer\//.test(path) ? 'viewer' : 'site';
  var privateText = surface !== 'site';
  var pt = /^pt\b/i.test(navigator.language || '');
  window.Sentry.init({
    // A placeholder: /ping/sentry takes it out and signs with the real one.
    dsn: 'https://tunnel@3dneweraai.com/0',
    tunnel: '/ping/sentry',
    release: 'newera-web@__RELEASE__',
    environment: 'production',
    sendDefaultPii: false,
    integrations: [
      window.Sentry.browserTracingIntegration(),
      window.Sentry.replayIntegration({
        maskAllText: privateText,
        maskAllInputs: true,
        blockAllMedia: privateText,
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
    replaysSessionSampleRate: 0.1,
    replaysOnErrorSampleRate: 1.0,
    initialScope: { tags: { surface: surface } },
  });
})();
