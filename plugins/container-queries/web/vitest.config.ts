import { panelTestConfig } from '../../web-common/panel-ui/vitest.panel.ts';
import panel from './vite.config.ts';

// The unit tests: the logic of the page script and the panel in happy-dom (no layout; the
// fixture's sizes are given), the panel's components compiled as its build compiles them. The
// real layout is the e2e suite (vitest.e2e.config.ts).
export default panelTestConfig(panel);
