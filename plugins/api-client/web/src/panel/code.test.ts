import { afterEach, describe, expect, it, vi } from 'vitest';
import { foldersOf, highlightOf } from './code';

describe('code and export choices', () => {
  afterEach(() => {
    vi.restoreAllMocks();
  });

  it('lists every folder, the ones above included', () => {
    const listed = (id: string) => ({ id, name: '', method: 'GET', url: '' });
    expect(foldersOf([listed('me.http'), listed('shop/users/create.http'), listed('shop/media/up.http'), listed('admin/x.http')])).toEqual([
      'admin',
      'shop',
      'shop/media',
      'shop/users',
    ]);
  });

  it('colours fetch and Playwright as JavaScript', () => {
    expect(highlightOf('fetch')).toBe('js');
    expect(highlightOf('playwright')).toBe('js');
    expect(highlightOf('curl')).toBeNull();
  });
});
