import { panelTestConfig } from '../../web-common/panel-ui/vitest.panel.ts';
import panel from './vite.config.ts';

// The panel's components compiled as its build compiles them. The collector imports the sync
// agent's selector code (agent/src/), outside this package; the freshness and fixture tests read
// the built collector and the Rust fixtures beside it.
export default panelTestConfig(panel, { allow: ['../../..'] });
