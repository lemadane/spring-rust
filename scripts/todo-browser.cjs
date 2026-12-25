// Optional browser check: install/provide Playwright, then run after cargo build -p todo-htmx.
const assert = require('node:assert/strict');
const { spawn } = require('node:child_process');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { chromium } = require('playwright');

(async () => {
  const temporary = fs.mkdtempSync(path.join(os.tmpdir(), 'spring-todo-browser-'));
  const environment = Object.fromEntries(Object.entries(process.env).filter(([key]) =>
    !/^(SPRING_|SERVER_|LOGGING_|MANAGEMENT_)/.test(key)));
  const server = spawn(path.resolve(__dirname, '../target/debug/todo-htmx'),
    ['--server.address=127.0.0.1', '--server.port=0', '--logging.format=json'],
    { cwd: temporary, env: environment, stdio: ['ignore', 'pipe', 'pipe'] });
  const exited = new Promise(resolve => server.once('close', resolve));
  let browser;
  try {
    const address = await new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(new Error('Server did not start')), 10000);
      let buffer = '';
      server.once('error', error => { clearTimeout(timer); reject(error); });
      server.once('exit', code => { clearTimeout(timer); reject(new Error(`Early server exit: ${code}`)); });
      server.stderr.on('data', bytes => process.stderr.write(bytes));
      server.stdout.on('data', bytes => {
        buffer += bytes;
        let end;
        while ((end = buffer.indexOf('\n')) >= 0) {
          const event = JSON.parse(buffer.slice(0, end));
          buffer = buffer.slice(end + 1);
          if (event.fields?.address) { clearTimeout(timer); resolve(event.fields.address); }
        }
      });
    });
    browser = await chromium.launch({ headless: true, executablePath: process.env.CHROME_PATH });
    const page = await browser.newPage({ viewport: { width: 1280, height: 1000 } });
    const errors = [];
    page.on('pageerror', error => errors.push(error.message));
    await page.goto(`http://${address}/`);
    await page.waitForFunction(() => window.htmx);
    await page.evaluate(() => { window.todoPageMarker = 'same-document'; });
    await page.getByLabel('New task', { exact: true }).fill('Learn RSSR');
    await page.getByRole('button', { name: 'Add task' }).click();
    await page.getByText('Learn RSSR', { exact: true }).waitFor();
    assert.equal(await page.getByLabel('New task', { exact: true }).inputValue(), '');
    await page.locator('summary').click();
    await page.getByLabel('Task title', { exact: true }).fill('Build a little todo app');
    await page.getByRole('button', { name: 'Save', exact: true }).click();
    await page.getByText('Build a little todo app', { exact: true }).waitFor();
    await page.getByRole('button', { name: 'Mark complete', exact: true }).click();
    await page.getByText('0 to do · 1 done', { exact: true }).waitFor();
    await page.getByRole('button', { name: 'Mark incomplete', exact: true }).click();
    await page.getByText('1 to do · 0 done', { exact: true }).waitFor();
    // Whitespace passes browser required validation but is rejected by the server.
    await page.getByLabel('New task', { exact: true }).fill('   ');
    await page.getByRole('button', { name: 'Add task' }).click();
    await page.getByRole('alert').waitFor();
    assert.match(await page.getByRole('alert').innerText(), /between 1 and 200/);
    assert.equal(await page.locator('.todo').count(), 1);
    await page.getByLabel('New task', { exact: true }).fill('Make time for a small win');
    await page.getByRole('button', { name: 'Add task' }).click();
    await page.getByText('Make time for a small win', { exact: true }).waitFor();
    assert.equal(await page.getByRole('alert').count(), 0);
    assert.equal(await page.evaluate(() => window.todoPageMarker), 'same-document');
    if (process.env.TODO_SCREENSHOT) await page.screenshot({ path: process.env.TODO_SCREENSHOT, fullPage: true });
    await page.getByRole('button', { name: 'Delete task', exact: true }).first().click();
    await page.waitForFunction(() => document.querySelectorAll('.todo').length === 1);
    await page.getByRole('button', { name: 'Delete task', exact: true }).click();
    await page.getByText('A fresh start.', { exact: true }).waitFor();
    assert.equal(await page.evaluate(() => window.todoPageMarker), 'same-document');
    assert.deepEqual(errors, []);
    console.log('PASS browser: HTMX add/edit/complete/reopen/delete and inline 422 without page reloads');

    const plain = await browser.newContext({ javaScriptEnabled: false });
    const fallback = await plain.newPage();
    await fallback.goto(`http://${address}/`);
    await fallback.getByLabel('New task', { exact: true }).fill('Without JavaScript');
    await fallback.getByRole('button', { name: 'Add task' }).click();
    await fallback.getByText('Without JavaScript', { exact: true }).waitFor();
    await fallback.locator('summary').click();
    await fallback.getByLabel('Task title', { exact: true }).fill('Plain forms work');
    await fallback.getByRole('button', { name: 'Save', exact: true }).click();
    await fallback.getByText('Plain forms work', { exact: true }).waitFor();
    await fallback.getByRole('button', { name: 'Mark complete', exact: true }).click();
    await fallback.getByText('0 to do · 1 done', { exact: true }).waitFor();
    await fallback.getByRole('button', { name: 'Delete task', exact: true }).click();
    await fallback.getByText('A fresh start.', { exact: true }).waitFor();
    console.log('PASS browser: CRUD with JavaScript disabled');

    await page.setViewportSize({ width: 375, height: 812 });
    await page.reload();
    await page.getByLabel('New task', { exact: true }).fill('A task on a small screen');
    await page.getByRole('button', { name: 'Add task' }).click();
    await page.getByText('A task on a small screen', { exact: true }).waitFor();
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), true);
    console.log('PASS browser: mobile layout and add action at 375px');
  } finally {
    if (browser) await browser.close();
    server.kill('SIGTERM');
    const timer = setTimeout(() => server.kill('SIGKILL'), 5000);
    await exited;
    clearTimeout(timer);
    fs.rmSync(temporary, { recursive: true, force: true });
  }
})().catch(error => { console.error(error); process.exitCode = 1; });
