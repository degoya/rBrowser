import { describe, expect, it } from 'vitest';
import { folderOfHash, nextStep, previousStep, settingsHash, startStep, STEPS } from './steps';

describe('the setup wizard steps', () => {
  it('are the owner decision\'s five with the AI agent step before the end (RB-091-09)', () => {
    expect(STEPS).toEqual(['welcome', 'plugins', 'project', 'basics', 'agent', 'done']);
  });

  it('start at the welcome, or at the project step the hint opens', () => {
    expect(startStep(null)).toBe('welcome');
    expect(startStep('project')).toBe('project');
    expect(startStep('nonsense')).toBe('welcome');
    expect(startStep('agent')).toBe('agent');
  });

  it('step forward and back and stop at the ends', () => {
    expect(nextStep('welcome')).toBe('plugins');
    expect(nextStep('basics')).toBe('agent');
    expect(nextStep('agent')).toBe('done');
    expect(nextStep('done')).toBe('done');
    expect(previousStep('plugins')).toBe('welcome');
    expect(previousStep('welcome')).toBe('welcome');
  });

  it('opens a setting in the same window by its route', () => {
    expect(settingsHash('ui.theme')).toBe('#/settings/ui.theme');
    expect(settingsHash('plugins', 'catalog')).toBe('#/settings/plugins?tab=catalog');
  });

  // RB-100-21: `project.open` opens the project step with a folder that has no project yet.
  it('reads the preset folder of the project step from the route, decoded', () => {
    expect(folderOfHash('#/setup/project?folder=%2Fhome%2Fme%2Fmy%20shop')).toBe('/home/me/my shop');
    expect(folderOfHash('#/setup/project?folder=C%3A%5CUsers%5Cme%5Cshop')).toBe('C:\\Users\\me\\shop');
    expect(folderOfHash('#/setup/project?folder=%5C%5Cwsl.localhost%5CUbuntu%5Chome%5Cme')).toBe('\\\\wsl.localhost\\Ubuntu\\home\\me');
    expect(folderOfHash('#/setup/project?folder=%2Fa%23b%3Fc%26d%3De%2Bf%25g')).toBe('/a#b?c&d=e+f%g');
    expect(folderOfHash('#/setup/project?folder=%2Fhome%2Fj%C3%BCrgen%2F%E6%97%A5')).toBe('/home/j\u00fcrgen/\u65e5');
  });

  it('has no preset folder without one, on another page, or for an empty or broken one', () => {
    expect(folderOfHash('')).toBeNull();
    expect(folderOfHash('#/setup/project')).toBeNull();
    expect(folderOfHash('#/setup?folder=%2Fhome')).toBeNull();
    expect(folderOfHash('#/settings/project?folder=%2Fhome')).toBeNull();
    expect(folderOfHash('#/setup/project?folder=')).toBeNull();
    expect(folderOfHash('#/setup/project?folder=%20%20')).toBeNull();
    expect(folderOfHash('#/setup/project?folder=%2Fa%00b')).toBeNull();
  });
});
