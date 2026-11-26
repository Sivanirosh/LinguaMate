const assert = require('node:assert/strict');
const { mkdirSync } = require('node:fs');
const { chromium } = require('playwright');

const url = process.env.READER_URL || 'http://127.0.0.1:4173';

async function bookFrame(page) {
  await page.waitForFunction(() => document.getElementById('loading').hidden);
  return page.frames().find(frame => frame.url() === 'about:srcdoc');
}

async function phraseRect(frame, phrase) {
  return frame.evaluate(phrase => {
    const paragraph = [...document.querySelectorAll('p')].find(p =>
      p.textContent.replace(/\s+/g, ' ').trim().startsWith('Als Gregor Samsa eines Morgens'));
    const walker = document.createTreeWalker(paragraph, NodeFilter.SHOW_TEXT);
    let text = '';
    const positions = [];
    while (walker.nextNode()) {
      const node = walker.currentNode;
      for (let i = 0; i < node.textContent.length; i++) {
        const char = node.textContent[i];
        if (/\s/.test(char) && (!text || text.endsWith(' '))) continue;
        text += /\s/.test(char) ? ' ' : char;
        positions.push([node, i]);
      }
    }
    const start = text.indexOf(phrase);
    if (start < 0) throw new Error(`Missing phrase: ${phrase}`);
    const range = document.createRange();
    range.setStart(...positions[start]);
    const [node, offset] = positions[start + phrase.length - 1];
    range.setEnd(node, offset + 1);
    const rect = range.getClientRects()[0];
    return { x: rect.x, y: rect.y, width: rect.width, height: rect.height };
  }, phrase);
}

async function point(page, frame, phrase) {
  const rect = await phraseRect(frame, phrase);
  const outer = await page.locator('#book').boundingBox();
  return { x: outer.x + rect.x + rect.width / 2, y: outer.y + rect.y + rect.height / 2 };
}

async function assertShellLayout(page) {
  const layout = await page.evaluate(() => {
    const rects = selectors => selectors.map(selector => {
      const r = document.querySelector(selector).getBoundingClientRect();
      return { selector, left: r.left, right: r.right, width: r.width, height: r.height };
    }).filter(r => r.width > 0);
    return {
      width: innerWidth,
      overflow: document.documentElement.scrollWidth > innerWidth,
      header: rects(['#contents-button', '.brand', '.book-identity', '#type-button', '#about-button']),
      footer: rects(['#chapter-button', '#help-button']),
    };
  });
  assert.equal(layout.overflow, false, 'Reader shell must not scroll horizontally');
  for (const row of [layout.header, layout.footer]) {
    for (const [i, rect] of row.entries()) {
      assert.ok(rect.left >= 0 && rect.right <= layout.width, `${rect.selector} stays in the viewport`);
      if (i) assert.ok(row[i - 1].right <= rect.left, `${rect.selector} does not overlap its neighbor`);
      if (rect.selector.endsWith('-button')) {
        assert.ok(rect.width >= 44 && rect.height >= 44, `${rect.selector} has a usable touch target`);
      }
    }
  }
}

(async () => {
  const browser = await chromium.launch({
    headless: true,
    ...(process.env.CHROMIUM_PATH ? { executablePath: process.env.CHROMIUM_PATH } : {}),
  });
  try {
    const context = await browser.newContext({ viewport: { width: 1440, height: 1000 } });
    const page = await context.newPage();
    const errors = [];
    const external = [];
    page.on('pageerror', error => { errors.push(error.message); console.error('Browser error:', error.stack); });
    page.on('request', request => {
      if (/^https?:/.test(request.url()) && !request.url().startsWith(url)) external.push(request.url());
    });
    await page.goto(url);
    let frame = await bookFrame(page);
    await assertShellLayout(page);
    assert.equal(await page.locator('#chapter-label').textContent(), 'Chapter I.');
    assert.equal(await page.locator('#help-status').textContent(), 'Sample help in view');
    await page.locator('#help-button').focus();
    await page.keyboard.press('Enter');
    assert.equal(await page.locator('#about-dialog').isVisible(), true);
    await page.keyboard.press('Escape');
    assert.equal(await page.locator('#help-button').evaluate(e => e === document.activeElement), true, 'Dialog returns focus to its trigger');
    await page.locator('#book-title').click();
    mkdirSync('test-results', { recursive: true });
    await page.screenshot({ path: 'test-results/desktop-reader.png' });
    assert.equal(await page.locator('#meaning').isVisible(), false);
    const layout = await frame.evaluate(() => {
      const p = document.querySelector('.dropcap');
      return { html: p.outerHTML, top: p.getBoundingClientRect().top, font: getComputedStyle(p).fontFamily, parent: p.parentElement.tagName,
        indent: getComputedStyle(p.nextElementSibling).textIndent, styles: document.querySelectorAll('link[rel=stylesheet]').length };
    });
    assert.equal(layout.parent, 'BODY', 'XHTML self-closing pre must not swallow the book');
    assert.match(layout.font, /Georgia/);
    assert.notEqual(layout.indent, '0px');
    assert.equal(layout.styles, 3, 'Keep all publication stylesheets');

    const first = await point(page, frame, 'unruhigen Träumen');
    await page.mouse.move(first.x, first.y);
    await page.waitForTimeout(100);
    assert.equal(await page.locator('#meaning').isVisible(), false, 'Passing hover must not open help');
    await page.locator('#meaning').waitFor({ state: 'visible' });
    assert.equal(await page.locator('#meaning-source').textContent(), 'unruhigen Träumen');
    assert.match(await page.locator('#meaning-text').textContent(), /troubled dreams/);
    assert.equal(await frame.locator('.dropcap').first().evaluate(e => e.outerHTML), layout.html, 'Help must not wrap or replace book text');
    assert.equal(await frame.locator('.dropcap').first().evaluate(e => e.getBoundingClientRect().top), layout.top, 'Help must not reflow the book');
    const tooltip = await page.locator('#meaning').boundingBox();
    const columnRight = await frame.locator('body').evaluate(e => e.getBoundingClientRect().right);
    assert.ok(tooltip.x >= columnRight, 'Use the desktop margin instead of covering the book');
    await page.mouse.move(tooltip.x + tooltip.width / 2, tooltip.y + tooltip.height / 2, { steps: 4 });
    await page.waitForTimeout(450);
    assert.equal(await page.locator('#meaning').isVisible(), true, 'Reader can move onto the explanation');
    await page.screenshot({ path: 'test-results/desktop-help.png' });
    await page.keyboard.press('Escape');
    assert.equal(await page.locator('#meaning').isVisible(), false);
    await page.mouse.move(10, 10);
    await page.mouse.move(first.x, first.y);
    await page.waitForTimeout(100);
    await page.keyboard.press('Escape');
    await page.waitForTimeout(450);
    assert.equal(await page.locator('#meaning').isVisible(), false, 'Dismissed pending help must not reopen');

    const other = await point(page, frame, 'Ungeziefer');
    await page.mouse.move(10, 10);
    await page.mouse.move(first.x, first.y);
    await page.waitForTimeout(70);
    await page.mouse.move(other.x, other.y);
    await page.locator('#meaning').waitFor({ state: 'visible' });
    assert.equal(await page.locator('#meaning-source').textContent(), 'ungeheueren Ungeziefer', 'Whole expression, not a literal word definition');
    await page.mouse.move(10, 10);
    await page.locator('#meaning').waitFor({ state: 'hidden' });

    await page.locator('#book').focus();
    await page.keyboard.press('Alt+ArrowDown');
    await page.locator('#meaning').waitFor({ state: 'visible' });
    assert.equal(await page.locator('#meaning-source').textContent(), 'eines Morgens');
    await page.keyboard.press('Escape');
    await page.keyboard.press('Alt+ArrowDown');
    await page.keyboard.press('Escape');
    await page.waitForTimeout(100);
    assert.equal(await page.locator('#meaning').isVisible(), false, 'Cancelled keyboard help must not reappear');

    await page.getByRole('button', { name: 'Reading appearance', exact: true }).click();
    await page.getByRole('button', { name: 'Increase text size' }).click();
    assert.equal(await page.locator('#font-size').textContent(), '24');
    assert.equal(await frame.locator('body').evaluate(e => getComputedStyle(e).fontSize), '24px');
    await page.keyboard.press('Escape');

    await page.getByRole('button', { name: 'Table of contents', exact: true }).click();
    assert.equal(await page.locator('#contents [aria-current="location"]').getAttribute('class'), 'chapter-entry');
    assert.equal(await page.locator('#contents [aria-current="location"] .current-marker').isVisible(), true);
    await page.screenshot({ path: 'test-results/contents.png' });
    await page.getByRole('button', { name: 'Chapter II.', exact: true }).click();
    await page.waitForTimeout(250);
    assert.equal(await page.locator('#chapter-label').textContent(), 'Chapter II.');
    assert.equal(await page.locator('#help-status').textContent(), 'Sample help · opening only');
    assert.equal(await page.locator('#help-button').getAttribute('data-available'), 'false');
    const chapterY = await frame.evaluate(() => scrollY);
    await page.reload();
    frame = await bookFrame(page);
    assert.ok(Math.abs((await frame.evaluate(() => scrollY)) - chapterY) < 3, 'Resume the same reading position');
    assert.equal(await frame.locator('body').evaluate(e => getComputedStyle(e).fontSize), '24px');

    await page.getByRole('button', { name: 'Table of contents', exact: true }).click();
    await page.getByRole('button', { name: 'Cover', exact: true }).click();
    await page.waitForTimeout(300);
    frame = page.frames().find(f => f.url() === 'about:srcdoc');
    const cover = await frame.locator('image').getAttribute('xlink:href');
    assert.ok(cover?.startsWith('blob:'), 'Original cover resource must resolve');
    await page.screenshot({ path: 'test-results/cover.png' });
    await page.getByRole('button', { name: 'Table of contents', exact: true }).click();
    await page.getByRole('button', { name: 'License & credits', exact: true }).click();
    await page.waitForTimeout(300);
    frame = page.frames().find(f => f.url() === 'about:srcdoc');
    assert.match(await frame.locator('body').textContent(), /Project Gutenberg/);
    assert.equal(await page.locator('#book').getAttribute('sandbox'), 'allow-same-origin allow-scripts');
    assert.match(await frame.locator('meta[http-equiv="Content-Security-Policy"]').getAttribute('content'), /script-src 'none'/);
    await frame.evaluate(() => {
      const script = document.createElement('script');
      script.textContent = 'window.bookScriptRan = true';
      document.body.append(script);
    });
    assert.equal(await frame.evaluate(() => window.bookScriptRan), undefined, 'Book scripts cannot execute');
    assert.deepEqual(external, [], 'No external requests while reading');
    assert.deepEqual(errors, []);
    await context.close();

    const mobile = await browser.newContext({ viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true, deviceScaleFactor: 1 });
    const phone = await mobile.newPage();
    await phone.goto(url);
    const phoneBook = await bookFrame(phone);
    await assertShellLayout(phone);
    await phone.screenshot({ path: 'test-results/mobile-reader.png' });
    const tap = await point(phone, phoneBook, 'unruhigen Träumen');
    await phone.touchscreen.tap(tap.x, tap.y);
    await phone.locator('#meaning').waitFor({ state: 'visible' });
    const bubble = await phone.locator('#meaning').boundingBox();
    assert.ok(bubble.x >= 0 && bubble.x + bubble.width <= 390);
    assert.ok(bubble.y >= 0 && bubble.y + bubble.height <= 844);
    assert.ok(tap.y < bubble.y || tap.y > bubble.y + bubble.height, 'Touch help leaves its source visible');
    assert.equal(await phone.evaluate(() => document.documentElement.scrollWidth <= innerWidth), true);
    await phone.screenshot({ path: 'test-results/mobile-help.png' });
    await phone.touchscreen.tap(20, 200);
    assert.equal(await phone.locator('#meaning').isVisible(), false);
    for (const width of [320, 650, 651, 768, 850, 851]) {
      await phone.setViewportSize({ width, height: 844 });
      await assertShellLayout(phone);
    }
    await phone.setViewportSize({ width: 320, height: 844 });
    await phone.getByRole('button', { name: 'Reading appearance', exact: true }).click();
    for (let i = 0; i < 5; i++) await phone.getByRole('button', { name: 'Increase text size' }).click();
    assert.equal(await phone.locator('#font-size').textContent(), '30');
    assert.equal(await phone.getByRole('button', { name: 'Increase text size' }).isDisabled(), true);
    await phone.keyboard.press('Escape');
    await phone.locator('#book').focus();
    await phone.keyboard.press('Alt+ArrowDown');
    await phone.locator('#meaning').waitFor({ state: 'visible' });
    const enlargedHelp = await phone.locator('#meaning').boundingBox();
    const readingArea = await phone.locator('#book').boundingBox();
    assert.ok(enlargedHelp.x >= 0 && enlargedHelp.x + enlargedHelp.width <= 320);
    assert.ok(enlargedHelp.y >= readingArea.y && enlargedHelp.y + enlargedHelp.height <= readingArea.y + readingArea.height, 'Enlarged-text help stays between the controls');
    const marks = await phone.locator('#source-mark > div').all();
    for (const mark of marks) {
      const source = await mark.boundingBox();
      assert.ok(source.y + source.height <= enlargedHelp.y || source.y >= enlargedHelp.y + enlargedHelp.height, 'Help leaves every source line visible');
    }
    await phone.waitForFunction(() => document.getElementById('chapter-label').textContent === 'Chapter I.');
    await phone.screenshot({ path: 'test-results/narrow-large-text-help.png' });
    await phone.keyboard.press('Escape');
    await phone.getByRole('button', { name: 'Table of contents', exact: true }).click();
    await phone.getByRole('button', { name: 'Chapter II.', exact: true }).click();
    await phone.waitForTimeout(250);
    await assertShellLayout(phone);
    await phone.locator('#help-button').click();
    assert.equal(await phone.locator('#about-dialog').isVisible(), true, 'Instructions remain accessible outside the sample passages');
    assert.equal(await phone.locator('#about-dialog').evaluate(e => e.scrollWidth <= e.clientWidth), true, 'Edition information fits a narrow screen');
    await mobile.close();

    const restricted = await browser.newContext();
    await restricted.addInitScript(() => Object.defineProperty(window, 'localStorage', { get() { throw new Error('Storage disabled'); } }));
    const privatePage = await restricted.newPage();
    await privatePage.goto(url);
    await bookFrame(privatePage);
    await restricted.close();
    console.log('PASS: responsive controls, help availability, focus return, EPUB fidelity, contextual hover, dismissal, keyboard, enlarged typography, navigation, resume, cover, sandbox, offline resources, touch, and unavailable storage.');
  } finally {
    await browser.close();
  }
})().catch(error => { console.error(error); process.exitCode = 1; });
