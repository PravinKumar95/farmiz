import { test, expect } from '@playwright/test';
import { clearSession, navigateSidebar, setupAppMocks, signInToDashboard } from './helpers';

test.describe('Settings Screen E2E Tests', () => {
  test.beforeEach(async ({ page }) => {
    await clearSession(page);
  });

  test('should switch UI language live and toggle light/dark theme', async ({ page }) => {
    await setupAppMocks(page);
    await signInToDashboard(page);
    await navigateSidebar(page, /Settings/i, /Settings/i);

    // Language switch: English -> Tamil -> English
    const langSelect = page.locator('select').filter({ hasText: 'English' });
    await expect(langSelect).toBeVisible();
    await langSelect.selectOption('ta-IN');

    // Sidebar Dashboard label and Settings heading translate immediately
    await expect(page.locator('[data-sidebar="menu-button"]').filter({ hasText: 'டாஷ்போர்டு' })).toBeVisible();
    await expect(page.getByRole('heading', { name: /அமைப்புகள்/ })).toBeVisible();

    await langSelect.selectOption('en-US');
    await expect(page.locator('[data-sidebar="menu-button"]').filter({ hasText: 'Dashboard' })).toBeVisible();
    await expect(page.getByRole('heading', { name: /Settings/ })).toBeVisible();

    // Theme toggle inside Settings screen (last button with aria-label="Toggle theme", distinct from header toggle)
    await expect
      .poll(async () => page.evaluate(() => document.documentElement.getAttribute('data-theme')))
      .toMatch(/^(light|dark)$/);
    const initialTheme = await page.evaluate(() => document.documentElement.getAttribute('data-theme'));
    const expectedNext = initialTheme === 'dark' ? 'light' : 'dark';
    const themeToggle = page.locator('button[aria-label="Toggle theme"]').last();
    await themeToggle.click();
    await expect
      .poll(async () => page.evaluate(() => document.documentElement.getAttribute('data-theme')))
      .toBe(expectedNext);

    await themeToggle.click();
    await expect
      .poll(async () => page.evaluate(() => document.documentElement.getAttribute('data-theme')))
      .toBe(initialTheme);
  });
});
