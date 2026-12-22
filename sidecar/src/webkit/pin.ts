// The WebKit build rBrowser installs (RB-040-04, threat model T11): the revision the pinned
// playwright-core names in its browsers.json, the Windows archive of that revision and our own
// SHA-256 of it; on macOS (RB-097-02) the archive of the host's macOS version and architecture
// (`MAC_PINS`, `hostPlatform`); on Linux (RB-097-05) the archive of the distribution Playwright
// builds for (`LINUX_PINS`). Playwright's installer checks no digest, so rBrowser downloads, verifies and
// unpacks the archive itself (install.ts) and never runs Playwright's CLI.
//
// The source of these values is scripts/lib/tool-versions.sh (RB_WEBKIT_*);
// scripts/tool-versions.sh --check holds this copy to it, and pin.test.ts holds the revision to
// the installed playwright-core. A new playwright-core means a new archive: download it from one
// of the mirrors below (the URL is `<mirror>/builds/webkit/<revision>/webkit-win64.zip`), compare
// the SHA-256 of two mirrors, and move every value here and in tool-versions.sh.

import { readFileSync } from 'node:fs';
import { cpus, release } from 'node:os';
import { join } from 'node:path';

/** A pinned archive. */
export interface Pin {
  playwright: string;
  revision: string;
  archive: string;
  sha256: string;
  bytes: number;
}

export const WEBKIT_PIN: Pin = {
  /** The playwright-core version the pin belongs to (sidecar/package.json). */
  playwright: '1.66.1',
  /** The `webkit` revision of that version's browsers.json. */
  revision: '2413',
  /** The archive for Windows x64 (Playwright's `win64` download path). */
  archive: 'webkit-win64.zip',
  /** Our SHA-256 of the archive, taken 2026-12-22 from both mirrors. */
  sha256: 'f795a2955469a3f21cca805b4e9b891a88621a35a4f7a291527036dc39affa4f',
  /** Its size in bytes: the progress without a Content-Length, and the download's ceiling. */
  bytes: 67566648,
};

/** The macOS builds (RB-097-02): Playwright names the host by its macOS version and CPU
 *  (`hostPlatform`), and macOS 14 keeps an older revision (browsers.json `revisionOverrides`).
 *  Our SHA-256s, taken 2026-12-22; cdn.playwright.dev redirects to the Microsoft mirror, which
 *  served them. One line each: scripts/tool-versions.sh --check holds them to
 *  scripts/lib/tool-versions.sh (RB_WEBKIT_MAC_*). */
export const MAC_PINS = {
  mac14: { playwright: '1.66.1', revision: '2251', archive: 'webkit-mac-14.zip', sha256: '50ce5d7004274b01b106dda5ceee6703013b7bd0d0384457cd93a524ced34202', bytes: 86430592 },
  'mac14-arm64': { playwright: '1.66.1', revision: '2251', archive: 'webkit-mac-14-arm64.zip', sha256: '2754eca5bab8773a6b1315528e7d8f342977ace799b3a91314e1be0cb324ee49', bytes: 82217310 },
  mac15: { playwright: '1.66.1', revision: '2413', archive: 'webkit-mac-15.zip', sha256: '2fc8ce6c7db5b61c428028486ff1976c68174913d6ab1df33e59fc7a995148b7', bytes: 92474609 },
  'mac15-arm64': { playwright: '1.66.1', revision: '2413', archive: 'webkit-mac-15-arm64.zip', sha256: '2f8f07eee3a47d32d04631d8c1ee6eb45897634541bb374aedc33aff67bd770b', bytes: 84312705 },
  mac26: { playwright: '1.66.1', revision: '2413', archive: 'webkit-mac-26.zip', sha256: 'ab42a5d279a4c283edee710c8d0211b6315ed24739e98ce62d14fc4387fc50b5', bytes: 93225312 },
  'mac26-arm64': { playwright: '1.66.1', revision: '2413', archive: 'webkit-mac-26-arm64.zip', sha256: '33342756fbc4a5252ba0d0ca3a8d98fd6ede82f4abad7bdef6b3196b3832cecf', bytes: 85014822 },
} as const satisfies Record<string, Pin>;

/** A macOS host with a pinned build. */
export type MacHost = keyof typeof MAC_PINS;

/** The Linux x64 builds (RB-097-05), per distribution as Playwright names them (`hostPlatform`).
 *  Our SHA-256s, taken 2026-12-22 from both mirrors. One line each: scripts/tool-versions.sh
 *  --check holds them to scripts/lib/tool-versions.sh (RB_WEBKIT_UBUNTU*, RB_WEBKIT_DEBIAN*). */
export const LINUX_PINS = {
  'ubuntu22.04-x64': { playwright: '1.66.1', revision: '2413', archive: 'webkit-ubuntu-22.04.zip', sha256: '8f61cceba0569eae6ccf7f9df6de219c250fbbd736e458ccbc1613804d7153f1', bytes: 117956531 },
  'ubuntu24.04-x64': { playwright: '1.66.1', revision: '2413', archive: 'webkit-ubuntu-24.04.zip', sha256: '16c5b6a01d0208bb79e554f0d18d43099c98530ad0598f3b594e71e759c801ea', bytes: 114968517 },
  'ubuntu26.04-x64': { playwright: '1.66.1', revision: '2413', archive: 'webkit-ubuntu-26.04.zip', sha256: 'bc42f3981a751908be69651e9e650471298db79e4c739222f591ed04fc3fcd08', bytes: 108442060 },
  'debian12-x64': { playwright: '1.66.1', revision: '2413', archive: 'webkit-debian-12.zip', sha256: 'e0a35320d1aa151322f0dae2d8b950e0da40d3a73438bd58e5eda299fe677ebd', bytes: 115229751 },
  'debian13-x64': { playwright: '1.66.1', revision: '2413', archive: 'webkit-debian-13.zip', sha256: '1a6392f1b0f3196f029d1bdb2459dedfc0604d632e33e014fd5d16676eb27346', bytes: 108959962 },
} as const satisfies Record<string, Pin>;

/** A Linux host with a pinned build. */
export type LinuxHost = keyof typeof LINUX_PINS;

/** A host with a pinned build. */
export type Host = 'win64' | MacHost | LinuxHost;

/** The distribution `/etc/os-release` names: its `ID` and `VERSION_ID`. */
export interface Distro {
  id: string;
  version: string;
}

/** `ID` and `VERSION_ID` of an os-release text (quotes taken off); null without an `ID`. */
export function parseOsRelease(text: string): Distro | null {
  const fields = new Map<string, string>();
  for (const line of text.split('\n')) {
    const at = line.indexOf('=');
    if (at <= 0) continue;
    const value = line.slice(at + 1).trim();
    fields.set(line.slice(0, at).trim(), value.length >= 2 && value.startsWith('"') && value.endsWith('"') ? value.slice(1, -1) : value);
  }
  const id = fields.get('ID');
  return id === undefined || id === '' ? null : { id, version: fields.get('VERSION_ID') ?? '' };
}

/** Playwright's Linux host (playwright-core's `hostPlatform`) where rBrowser pins its build: Ubuntu
 *  22.04 and newer and its derivatives, Debian 12 and 13 (13 for testing without a version);
 *  any other distribution takes the Ubuntu 24.04 build, as Playwright does. */
function linuxHost(arch: string, distro: Distro | null): LinuxHost | null {
  if (arch !== 'x64') return null;
  const major = Number.parseInt(distro?.version ?? '', 10);
  if (distro !== null && ['ubuntu', 'pop', 'neon', 'tuxedo'].includes(distro.id)) {
    if (!Number.isInteger(major) || major < 22) return null;
    return major < 24 ? 'ubuntu22.04-x64' : major < 26 ? 'ubuntu24.04-x64' : 'ubuntu26.04-x64';
  }
  if (distro?.id === 'linuxmint') {
    if (!Number.isInteger(major) || major <= 20) return null;
    return major === 21 ? 'ubuntu22.04-x64' : 'ubuntu24.04-x64';
  }
  if (distro !== null && ['debian', 'raspbian'].includes(distro.id)) {
    if (distro.version === '12') return 'debian12-x64';
    if (distro.version === '13' || distro.version === '') return 'debian13-x64';
    return null;
  }
  return 'ubuntu24.04-x64';
}

/** The last macOS version Playwright builds WebKit for; a newer one takes its build. */
const LAST_MACOS = 26;

/** Playwright's name of this system for its downloads (playwright-core's `hostPlatform`):
 *  `win64` on Windows x64, `mac<version>[-arm64]` on macOS 14 and newer (by the Darwin version
 *  `release`, arm64 when a CPU is Apple's), the distribution's build on Linux x64 (`distro`, from
 *  `/etc/os-release`), null where rBrowser pins no WebKit build. */
export function hostPlatform(
  platform: NodeJS.Platform,
  arch: string,
  release: string,
  cpuModels: readonly string[],
  distro: Distro | null = null,
): Host | null {
  if (platform === 'win32') return arch === 'x64' ? 'win64' : null;
  if (platform === 'linux') return linuxHost(arch, distro);
  if (platform !== 'darwin') return null;
  const darwin = Number.parseInt(release.split('.')[0] ?? '', 10);
  // Darwin 23 is macOS 14; Playwright builds nothing older for this WebKit.
  if (!Number.isInteger(darwin) || darwin < 23) return null;
  const version = darwin < 25 ? 14 + (darwin - 23) : Math.min(darwin + 1, LAST_MACOS);
  const apple = cpuModels.some((model) => model.includes('Apple'));
  return `mac${version}${apple ? '-arm64' : ''}` as MacHost;
}

/** This machine's `hostPlatform`. */
export function currentHost(): Host | null {
  const osRelease = process.platform === 'linux' ? readTextOrNull('/etc/os-release') : null;
  const distro = osRelease === null ? null : parseOsRelease(osRelease);
  return hostPlatform(process.platform, process.arch, release(), cpus().map((cpu) => cpu.model), distro);
}

/** Why there is no WebKit on this system. */
export const NO_BUILD = 'rBrowser pins a WebKit build for Windows x64, macOS 14 or newer and Linux x64 (Ubuntu 22.04 or newer, Debian 12 or 13) only';

/** The pinned archive of `host`; null without one. */
export function pinFor(host: Host | null): Pin | null {
  if (host === null) return null;
  if (host === 'win64') return WEBKIT_PIN;
  return host in LINUX_PINS ? LINUX_PINS[host as LinuxHost] : MAC_PINS[host as MacHost];
}

/** Playwright's download mirrors (playwright-core's `PLAYWRIGHT_CDN_MIRRORS`), tried in order. */
export const MIRRORS = [
  'https://cdn.playwright.dev/dbazure/download/playwright',
  'https://playwright.download.prss.microsoft.com/dbazure/download/playwright',
] as const;

/** The archive's URL on each mirror. */
export function archiveUrls(pin: Pin = WEBKIT_PIN): string[] {
  return MIRRORS.map((mirror) => `${mirror}/builds/webkit/${pin.revision}/${pin.archive}`);
}

/** The build's folder under the browsers path, as Playwright names it. */
export function buildDirName(revision: string = WEBKIT_PIN.revision): string {
  return `webkit-${revision}`;
}

/** The executable inside the build folder (Playwright's `EXECUTABLE_PATHS.webkit`). */
export function executableName(platform: NodeJS.Platform): string {
  return platform === 'win32' ? 'Playwright.exe' : 'pw_run.sh';
}

/** The marker Playwright writes after a complete install; its launcher looks for it too. */
export const MARKER = 'INSTALLATION_COMPLETE';

/** rBrowser's own marker, written last: the SHA-256 of the archive the build was unpacked from.
 *  Only a build whose marker names the pinned archive counts as installed - a folder Playwright
 *  or anything else left behind with `INSTALLATION_COMPLETE` does not. */
export const PIN_MARKER = 'RBROWSER_PIN';

/** Whether `dir` holds the build of `pin`, by its `PIN_MARKER`; `readText` answers null for a
 *  file it cannot read. */
export function isPinnedBuild(dir: string, readText: (path: string) => string | null, pin: Pin = WEBKIT_PIN): boolean {
  return readText(join(dir, PIN_MARKER))?.trim() === pin.sha256;
}

/** A small file's text, or null when it cannot be read. */
export function readTextOrNull(path: string): string | null {
  try {
    return readFileSync(path, 'utf8');
  } catch {
    return null;
  }
}
