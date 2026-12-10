import { panelTestConfig } from '../../web-common/panel-ui/vitest.panel.ts';
import panel from './vite.config.ts';

// The panel's components compiled as its build compiles them; the tests read the plugin's
// files (the page script, the component's storage operations) from outside this folder.
export default panelTestConfig(panel, { url: 'http://127.0.0.1:18767/storage/index.html' });
