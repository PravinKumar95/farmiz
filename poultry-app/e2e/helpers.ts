import { expect, Page } from '@playwright/test';

export function createMockJwt(): string {
  const header = Buffer.from(JSON.stringify({ alg: 'none', typ: 'JWT' })).toString('base64url');
  const payload = Buffer.from(
    JSON.stringify({
      sub: 'usr-mock-123',
      email: 'mockuser@farmiz.com',
      exp: Math.floor(Date.now() / 1000) + 86400 * 30,
    })
  ).toString('base64url');
  return `${header}.${payload}.mockSignature`;
}

export interface MockStore {
  production?: Array<Record<string, any>>;
  productionSummary?: Array<Record<string, any>>;
  eggSales?: Array<Record<string, any>>;
  brokenSales?: Array<Record<string, any>>;
  purchases?: Array<Record<string, any>>;
  feed?: Array<Record<string, any>>;
  labor?: Array<Record<string, any>>;
  employees?: Array<Record<string, any>>;
  parties?: Array<Record<string, any>>;
  ledgers?: Record<string, Array<Record<string, any>>>;
}

function wireCrudRoute(
  page: Page,
  pattern: RegExp,
  items: Array<Record<string, any>>,
  idPrefix: string
) {
  return page.route(pattern, async (route) => {
    const method = route.request().method();
    const url = route.request().url();

    if (method === 'GET') {
      await route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify(items),
      });
    } else if (method === 'POST') {
      const data = route.request().postDataJSON();
      const created = {
        ...data,
        id: data.id && data.id.length > 0 ? data.id : `${idPrefix}-${Date.now()}-${Math.floor(Math.random() * 1000)}`,
      };
      items.unshift(created);
      await route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify(created),
      });
    } else if (method === 'PUT') {
      const data = route.request().postDataJSON();
      const parts = url.split('?')[0].split('/');
      const id = parts[parts.length - 1] || data.id;
      const idx = items.findIndex((item) => item.id === id);
      if (idx !== -1) {
        items[idx] = { ...items[idx], ...data, id };
      }
      await route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify(idx !== -1 ? items[idx] : data),
      });
    } else if (method === 'DELETE') {
      const parts = url.split('?')[0].split('/');
      const id = parts[parts.length - 1];
      const idx = items.findIndex((item) => item.id === id);
      if (idx !== -1) {
        items.splice(idx, 1);
      }
      await route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({ message: 'Deleted' }),
      });
    } else {
      await route.continue();
    }
  });
}

/**
 * Registers mocked backend routes for all Farmiz endpoints.
 * More specific routes are registered last because Playwright evaluates them LIFO.
 */
export async function setupAppMocks(page: Page, initial: MockStore = {}) {
  const production = [...(initial.production ?? [])];
  const productionSummary = [...(initial.productionSummary ?? [])];
  const eggSales = [...(initial.eggSales ?? [])];
  const brokenSales = [...(initial.brokenSales ?? [])];
  const purchases = [...(initial.purchases ?? [])];
  const feed = [...(initial.feed ?? [])];
  const labor = [...(initial.labor ?? [])];
  const employees = [...(initial.employees ?? [])];
  const parties = [...(initial.parties ?? [])];
  const ledgers = initial.ledgers ?? {};

  await page.route(/\/api\/auth\/signin/, async (route) => {
    await route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: JSON.stringify({
        token: createMockJwt(),
        session_cookies: ['session=mock-cookie-value'],
      }),
    });
  });

  // Broad routes first
  await wireCrudRoute(page, /\/api\/production(\/.*)?/, production, 'prod');
  await wireCrudRoute(page, /\/api\/sales\/egg(\/.*)?/, eggSales, 'sale');
  await wireCrudRoute(page, /\/api\/sales\/broken(\/.*)?/, brokenSales, 'bsale');
  await wireCrudRoute(page, /\/api\/purchases(\/.*)?/, purchases, 'pur');
  await wireCrudRoute(page, /\/api\/feed(\/.*)?/, feed, 'feed');
  await wireCrudRoute(page, /\/api\/labor(\/.*)?/, labor, 'lab');
  await wireCrudRoute(page, /\/api\/employees(\/.*)?/, employees, 'emp');
  await wireCrudRoute(page, /\/api\/parties(\/.*)?/, parties, 'party');

  // Specific nested routes last (matched first by Playwright)
  await page.route(/\/api\/production\/summary(\/.*)?/, async (route) => {
    const method = route.request().method();
    if (method === 'GET') {
      await route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify(productionSummary),
      });
    } else if (method === 'PUT') {
      const data = route.request().postDataJSON();
      const parts = route.request().url().split('?')[0].split('/');
      const date = decodeURIComponent(parts[parts.length - 1] || '');
      const updated = { date, ...data, updated_at: new Date().toISOString() };
      const idx = productionSummary.findIndex((s) => s.date === date);
      if (idx !== -1) productionSummary[idx] = updated;
      else productionSummary.unshift(updated);
      await route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify(updated),
      });
    } else {
      await route.continue();
    }
  });

  await page.route(/\/api\/parties\/[^/]+\/ledger/, async (route) => {
    const match = route.request().url().match(/\/api\/parties\/([^/?#]+)\/ledger/);
    const id = match ? decodeURIComponent(match[1]) : '';
    await route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: JSON.stringify(ledgers[id] ?? []),
    });
  });
}

export async function clearSession(page: Page) {
  await page.goto('/farmiz/');
  await page.evaluate(() => localStorage.clear());
}

export async function signInToDashboard(page: Page) {
  await page.goto('/farmiz/signin');
  await expect(page.getByText('Welcome back')).toBeVisible({ timeout: 15000 });
  await page.locator('#signin_email').fill('testuser@farmiz.com');
  await page.locator('#signin_password').fill('TestPassword123!');
  await page.getByRole('button', { name: 'Sign In' }).click();
  await expect(page.getByText('Navigation', { exact: true })).toBeVisible({ timeout: 15000 });
  await expect(page.getByRole('heading', { name: /Dashboard/i })).toBeVisible({ timeout: 15000 });
}

export async function navigateSidebar(page: Page, label: RegExp, heading?: RegExp) {
  const btn = page.locator('[data-sidebar="menu-button"]').filter({ hasText: label });
  await expect(btn).toBeVisible({ timeout: 10000 });
  await btn.click();
  if (heading) {
    await expect(page.getByRole('heading', { name: heading })).toBeVisible({ timeout: 15000 });
  }
}
