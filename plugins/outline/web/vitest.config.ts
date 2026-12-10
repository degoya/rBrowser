import { panelTestConfig } from '../../web-common/panel-ui/vitest.panel.ts';
import panel from './vite.config.ts';

// The panel's components compiled as its build compiles them. The collector imports the sync
// agent's selector code (agent/src/) and the fixture page (tests/fixtures/site/outline/), both
// outside this package; the freshness tests read the built files beside it.
export default panelTestConfig(panel, { allow: ['../../..'] });
