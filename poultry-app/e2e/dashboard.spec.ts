import { test, expect } from '@playwright/test';
import { clearSession, setupAppMocks, signInToDashboard } from './helpers';

const sampleProduction = [
  {
    id: 'prod-1',
    date: '2026-12-20',
    shed_name: 'Batch A',
    total_trays: 53.0,
    egg_count_good: 1500,
    egg_count_damaged: 2.0,
    dirty_cat1: 1.0,
    dirty_cat2: 0.0,
    production_percentage: 80.0,
    stock_in_trays: 100.0,
    mortality_count: 2,
    cull_count: 0,
    feed_consumed_kg: 0.0,
    flock_size: 1990,
    notes: 'Good morning lay',
    user_id: 'usr-1',
    created_at: '2026-12-20T08:00:00Z',
  },
  {
    id: 'prod-2',
    date: '2026-12-20',
    shed_name: 'Batch B',
    total_trays: 41.0,
    egg_count_good: 1200,
    egg_count_damaged: 1.0,
    dirty_cat1: 0.0,
    dirty_cat2: 0.0,
    production_percentage: 86.0,
    stock_in_trays: 80.0,
    mortality_count: 1,
    cull_count: 0,
    feed_consumed_kg: 0.0,
    flock_size: 1430,
    notes: null,
    user_id: 'usr-1',
    created_at: '2026-12-20T08:15:00Z',
  },
  {
    id: 'prod-3',
    date: '2026-10-10',
    shed_name: 'Batch A',
    total_trays: 30.0,
    egg_count_good: 900,
    egg_count_damaged: 0.0,
    dirty_cat1: 0.0,
    dirty_cat2: 0.0,
    production_percentage: 72.0,
    stock_in_trays: 50.0,
    mortality_count: 0,
    cull_count: 0,
    feed_consumed_kg: 0.0,
    flock_size: 1250,
    notes: null,
    user_id: 'usr-1',
    created_at: '2026-10-10T08:00:00Z',
  },
];

test.describe('Dashboard Analytics Screen E2E Tests', () => {
  test.beforeEach(async ({ page }) => {
    await clearSession(page);
  });

  test('should land on Dashboard by default and show KPIs and analytics panels', async ({ page }) => {
    await setupAppMocks(page, { production: sampleProduction });
    await signInToDashboard(page);

    // Core KPI cards rendered
    await expect(page.getByText('Total Eggs Produced', { exact: true })).toBeVisible();
    await expect(page.getByText('Per Day Production', { exact: true })).toBeVisible();
    await expect(page.getByText('Good Egg Rate', { exact: true })).toBeVisible();
    await expect(page.getByText('Avg Laying Yield', { exact: true })).toBeVisible();

    // Auto-anchored to latest logged week containing 2026-12-20: 1590 + 1230 = 2,820 eggs
    await expect(page.getByText('2,820', { exact: true }).first()).toBeVisible();

    // Core visual panels
    await expect(page.getByRole('heading', { name: 'Per Day Production (7 Days)' })).toBeVisible();
    await expect(page.getByRole('heading', { name: 'Quality & Defect Mix' })).toBeVisible();
    await expect(page.getByRole('heading', { name: 'Batch Performance' })).toBeVisible();
    await expect(page.getByRole('heading', { name: 'Daily Log Snapshot' })).toBeVisible();
  });

  test('should switch timeframes and support Day/Week/Month granularity in All Time mode', async ({ page }) => {
    await setupAppMocks(page, { production: sampleProduction });
    await signInToDashboard(page);

    // Wait for initial data load & auto-anchor to 2026-12-20 before switching timeframes
    await expect(page.getByText('2,820', { exact: true }).first()).toBeVisible();

    const timeframeTabs = page.getByRole('tablist', { name: 'Timeframe filter' });

    // Daily view shows 14-day context (if today has no records yet, click Jump to Latest)
    await timeframeTabs.getByRole('tab', { name: 'Daily' }).click();
    const jumpLatestBtn = page.getByRole('button', { name: /Jump to Latest/i });
    const dailyHeading = page.getByRole('heading', { name: '14-Day Production Context' });
    const needsJump = await Promise.race([
      jumpLatestBtn.waitFor({ state: 'visible', timeout: 5000 }).then(() => true).catch(() => false),
      dailyHeading.waitFor({ state: 'visible', timeout: 5000 }).then(() => false).catch(() => false),
    ]);
    if (needsJump) {
      await jumpLatestBtn.click();
    }
    await expect(dailyHeading).toBeVisible();

    // Monthly view
    await timeframeTabs.getByRole('tab', { name: 'Monthly' }).click();
    await expect(page.getByRole('heading', { name: 'Daily Production Trend' })).toBeVisible();

    // All Time view spans 71 days (Oct 10 -> Dec 20) => auto-selects Weekly bucketing
    await timeframeTabs.getByRole('tab', { name: 'All' }).click();
    await expect(page.getByText('3,720', { exact: true }).first()).toBeVisible();
    await expect(page.getByRole('heading', { name: 'Production Over Time (Weekly)' })).toBeVisible();

    // Manual granularity override toggles
    await page.getByRole('button', { name: 'Month', exact: true }).click();
    await expect(page.getByRole('heading', { name: 'Production Over Time (Monthly)' })).toBeVisible();

    await page.getByRole('button', { name: 'Day', exact: true }).click();
    await expect(page.getByRole('heading', { name: 'Production Over Time (Daily)' })).toBeVisible();
  });

  test('should filter analytics by batch chips and leaderboard rows, and toggle chart controls', async ({ page }) => {
    await setupAppMocks(page, { production: sampleProduction });
    await signInToDashboard(page);

    // Filter via batch chip
    const batchGroup = page.getByRole('group', { name: 'Batch filter' });
    await batchGroup.getByRole('button', { name: 'Batch B' }).click();
    await expect(page.getByText('1,230', { exact: true }).first()).toBeVisible();

    // Clear via All Batches chip
    await batchGroup.getByRole('button', { name: 'All Batches' }).click();
    await expect(page.getByText('2,820', { exact: true }).first()).toBeVisible();

    // Click Batch A in leaderboard to focus, click again to clear
    const leaderboardRowA = page.locator('button', { hasText: 'Batch A' }).filter({ hasText: '1,590 eggs' });
    await leaderboardRowA.click();
    await expect(page.getByText('1,590', { exact: true }).first()).toBeVisible();
    await leaderboardRowA.click();
    await expect(page.getByText('2,820', { exact: true }).first()).toBeVisible();

    // Toggle Area mode and Yield % overlay
    await page.getByRole('button', { name: 'Area', exact: true }).click();
    await page.getByRole('button', { name: 'Yield %', exact: true }).click();
    await page.getByRole('button', { name: 'Bars', exact: true }).click();

    // Navigate to Production Log via CTA button
    await page.getByRole('button', { name: 'Full Production Log →' }).click();
    await expect(page.getByRole('heading', { name: /Production Log/i })).toBeVisible({ timeout: 15000 });
  });

  test('should show empty state when no production logs exist', async ({ page }) => {
    await setupAppMocks(page, { production: [] });
    await signInToDashboard(page);

    await expect(page.getByRole('heading', { name: 'No production logs yet' })).toBeVisible();
    await expect(page.getByRole('button', { name: '+ Log First Production Entry' })).toBeVisible();
  });
});
