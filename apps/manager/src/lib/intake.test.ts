import { describe, expect, it } from 'vitest';
import { classify, imageInHtml, type Carried } from './intake';

const none: Carried = { files: [], uriList: '', html: '', text: '' };

describe('classify', () => {
  it('prefers the picture URL in dragged HTML over the attached copy', () => {
    const file = new File(['x'], 'photo.jpg');
    const html = '<a href="https://site.com/page"><img alt="" src="https://cdn.site.com/p.jpg?w=1&amp;h=2"></a>';
    expect(classify({ ...none, files: [file], html })).toEqual([{ kind: 'url', url: 'https://cdn.site.com/p.jpg?w=1&h=2' }]);
  });

  it('takes files when there is no web picture', () => {
    const file = new File(['x'], 'a.png');
    expect(classify({ ...none, files: [file], html: '<img src="blob:abc">' })).toEqual([{ kind: 'file', file }]);
  });

  it('reads URLs, quoted paths and file URLs from text, once each', () => {
    const text = 'https://a.com/x.png\n"C:\\Users\\me\\Pictures\\b.jpg"\nfile:///D:/w/c%20d.png\nhttps://a.com/x.png\nnot a source';
    expect(classify({ ...none, text })).toEqual([
      { kind: 'url', url: 'https://a.com/x.png' },
      { kind: 'path', path: 'C:\\Users\\me\\Pictures\\b.jpg' },
      { kind: 'path', path: 'D:/w/c d.png' },
    ]);
  });

  it('uses the uri-list before plain text and skips its comments', () => {
    expect(classify({ ...none, uriList: '# from browser\r\nhttps://b.com/y.webp', text: 'ignored' })).toEqual([
      { kind: 'url', url: 'https://b.com/y.webp' },
    ]);
  });

  it('keeps an inline picture as data', () => {
    expect(classify({ ...none, html: "<img src='data:image/png;base64,AAAA'>" })).toEqual([
      { kind: 'data', dataUrl: 'data:image/png;base64,AAAA' },
    ]);
  });
});

describe('imageInHtml', () => {
  it('finds unquoted sources and nothing in plain markup', () => {
    expect(imageInHtml('<IMG SRC=https://x.com/a.gif width=3>')).toBe('https://x.com/a.gif');
    expect(imageInHtml('<p>hi</p>')).toBeNull();
  });
});
