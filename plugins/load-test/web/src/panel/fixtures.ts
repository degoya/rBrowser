// The load test panel's state as the op `state` of its tool `panel` answers it (RB-096-07 panel
// tests, RB-090-08 accessibility test): a trusted workspace, one request, one scenario, the
// settings' limits, nothing running.

export const STATE = {
  trusted: true,
  environment: null,
  environments: ['local'],
  requests: [{ id: 'ping.http', name: 'Ping', method: 'GET', url: 'http://localhost:3000/ping' }],
  scenarios: [{ id: 'smoke.json', name: 'Smoke' }],
  limits: { maxUsers: 50, maxRps: 200, maxDurationS: 300 },
  hosts: { own: ['localhost'], local: ['localhost', '127.0.0.1', '[::1]'], confirmed: [] },
  running: false,
  run: null,
  reports: [],
};
