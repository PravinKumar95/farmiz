import { test, expect } from '@playwright/test';
import { clearSession, navigateSidebar, setupAppMocks, signInToDashboard } from './helpers';

const sampleProduction = [
  {
    id: 'prod-1',
    date: '2026-12-20',
    shed_name: 'Batch A',
    total_trays: 60.0,
    egg_count_good: 1500, // 50.0 good trays
    egg_count_damaged: 10.0, // 10.0 broken trays
    dirty_cat1: 0.0,
    dirty_cat2: 0.0,
    production_percentage: 80.0,
    stock_in_trays: 50.0,
    mortality_count: 0,
    cull_count: 0,
    feed_consumed_kg: 0.0,
    flock_size: 2000,
    notes: null,
    user_id: 'usr-1',
    created_at: '2026-12-20T08:00:00Z',
  },
];

const sampleParties = [
  { id: 'party-cust-1', name: 'Sri Murugan Traders', party_type: 'CUSTOMER', current_balance: 500.0 },
  { id: 'party-bak-1', name: 'Fresh Bakery', party_type: 'BAKERY', current_balance: 0.0 },
];

const sampleEggSales = [
  {
    id: 'sale-1',
    date: '2026-12-20',
    party_name: 'Sri Murugan Traders',
    party_id: 'party-cust-1',
    quantity_boxes: 1,
    total_eggs: 300, // 10.0 trays sold -> 40.0 good trays remaining
    size: 'Mixed',
    gross_rate: 5.5,
    less_discount: 0.5,
    net_rate: 5.0,
    total_amount: 1500.0,
    received_amount: 1000.0,
    payment_mode: 'Cash',
    balance: 500.0,
    user_id: 'usr-1',
    created_at: '2026-12-20T10:00:00Z',
  },
];

const sampleBrokenSales = [
  {
    id: 'bsale-1',
    date: '2026-12-20',
    bakery_name: 'Fresh Bakery',
    party_id: 'party-bak-1',
    trays_sold: 3, // 7.0 broken trays remaining
    rate: 120.0,
    amount: 360.0,
    payment_received: 200.0,
    return_trays: 1,
    empty_trays_balance: 2,
    balance_amount: 160.0,
    user_id: 'usr-1',
    created_at: '2026-12-20T11:00:00Z',
  },
];

test.describe('Sales Screen E2E Tests', () => {
  test.beforeEach(async ({ page }) => {
    await clearSession(page);
  });

  test('should sync stock from production, compute NECC rate & 3-way volumes, warn on over-dispatch, and create a standard sale', async ({ page }) => {
    await setupAppMocks(page, {
      production: sampleProduction,
      parties: sampleParties,
      eggSales: sampleEggSales,
      brokenSales: sampleBrokenSales,
    });
    await signInToDashboard(page);
    await navigateSidebar(page, /Sales/i, /Sales/i);

    await expect(page.locator('table').getByRole('cell', { name: 'Sri Murugan Traders' })).toBeVisible();
    await expect(page.locator('table tfoot')).toContainText('₹1500.00');

    // Open Add Sale dialog
    await page.getByRole('button', { name: /\+ Add Sale|Add Sale/i }).click();
    const dialog = page.getByRole('dialog');
    await expect(dialog.getByRole('heading', { name: 'Add Standard Egg Sale' })).toBeVisible();

    // Live stock sync: 50 produced - 10 sold = 40.0 Trays
    await expect(dialog.getByText('40.0 Trays', { exact: true })).toBeVisible();

    // Over-dispatch warning when exceeding available stock
    await dialog.locator('#sale-trays').fill('50');
    await expect(dialog.getByText('Dispatch exceeds current production stock by 10.0 trays!')).toBeVisible();

    // 3-way volume sync: 14 trays = 2 boxes = 420 eggs
    await dialog.locator('#sale-trays').fill('14');
    await expect(dialog.locator('#sale-boxes')).toHaveValue('2');
    await expect(dialog.locator('#sale-eggs')).toHaveValue('420');

    // Select customer party
    await dialog.getByRole('combobox').selectOption('party-cust-1');
    await expect(dialog.getByText('₹500.00 (Due)')).toBeVisible();

    // NECC gross rate minus discount = net rate
    await dialog.locator('#gross-rate').fill('5.50');
    await dialog.locator('#less-discount').fill('0.25');
    await expect(dialog.getByText('₹5.25 / egg')).toBeVisible();
    await expect(dialog.getByText('₹ 2205.00').first()).toBeVisible();

    // Fill full payment via shortcut button
    await dialog.getByRole('button', { name: 'Fill Full ₹2205.00' }).click();
    await expect(dialog.locator('#sale-received')).toHaveValue(/^2205(\.00)?$/);

    // Save sale
    await dialog.getByRole('button', { name: 'Save Sale' }).click();
    await expect(dialog).not.toBeVisible({ timeout: 10000 });
    await expect(page.getByText('Egg sale created successfully.')).toBeVisible({ timeout: 10000 });
    const newSaleRow = page.locator('table tbody tr').filter({ hasText: '420 Eggs' });
    await expect(newSaleRow).toContainText('₹2205.00');
    await expect(newSaleRow).toContainText('₹0.00');
    await expect(page.locator('table tfoot')).toContainText('₹3705.00');
  });

  test('should edit and delete a standard egg sale', async ({ page }) => {
    await setupAppMocks(page, {
      production: sampleProduction,
      parties: sampleParties,
      eggSales: sampleEggSales,
    });
    await signInToDashboard(page);
    await navigateSidebar(page, /Sales/i, /Sales/i);

    const firstRow = page.locator('table tbody tr').first();
    await firstRow.getByRole('button', { name: 'Edit' }).click();
    const dialog = page.getByRole('dialog');
    await expect(dialog.getByRole('heading', { name: 'Edit Standard Egg Sale' })).toBeVisible();
    await dialog.locator('#sale-received').fill('1500');
    await dialog.getByRole('button', { name: 'Update Sale' }).click();
    await expect(dialog).not.toBeVisible({ timeout: 10000 });
    await expect(page.getByText('Egg sale updated successfully.')).toBeVisible({ timeout: 10000 });

    // Delete with confirmation
    await firstRow.getByRole('button', { name: 'Delete' }).click();
    await expect(page.getByRole('heading', { name: 'Delete Sale Record' })).toBeVisible();
    await page.locator('div[class*="fixed inset-0"]').getByRole('button', { name: 'Delete' }).click();
    await expect(page.getByText('Sale record deleted successfully.')).toBeVisible({ timeout: 10000 });
    await expect(page.getByText('No Standard Egg Sales Found')).toBeVisible();
  });

  test('should track broken egg sales, broken stock sync, and empty plastic trays balance', async ({ page }) => {
    await setupAppMocks(page, {
      production: sampleProduction,
      parties: sampleParties,
      brokenSales: sampleBrokenSales,
    });
    await signInToDashboard(page);
    await navigateSidebar(page, /Sales/i, /Sales/i);

    await page.getByRole('button', { name: 'Broken', exact: true }).click();
    await expect(page.locator('table').getByRole('cell', { name: 'Fresh Bakery' })).toBeVisible();

    await page.getByRole('button', { name: /\+ Add Sale|Add Sale/i }).click();
    const dialog = page.getByRole('dialog');
    await expect(dialog.getByRole('heading', { name: 'Add Broken Egg Sale' })).toBeVisible();

    // 10 produced broken trays - 3 sold = 7.0 Trays
    await expect(dialog.getByText('7.0 Trays', { exact: true })).toBeVisible();

    await dialog.getByRole('combobox').selectOption('party-bak-1');
    await dialog.locator('#broken-trays').fill('4');
    await dialog.locator('#broken-rate').fill('120');
    await dialog.locator('#return-trays').fill('1');
    await expect(dialog.getByText('3 Trays Owed')).toBeVisible();
    await expect(dialog.getByText('₹ 480.00').first()).toBeVisible();

    await dialog.getByRole('button', { name: 'Save Sale' }).click();
    await expect(dialog).not.toBeVisible({ timeout: 10000 });
    await expect(page.getByText('Broken egg sale created successfully.')).toBeVisible({ timeout: 10000 });
    await expect(page.locator('table').getByRole('cell', { name: '3 due' })).toBeVisible();
    await expect(page.locator('table tfoot')).toContainText('₹840.00');

    // Switch to Cards layout
    await page.locator('button[title="Cards Layout"]').click();
    await expect(page.locator('table')).not.toBeVisible();
    await expect(page.getByText('Fresh Bakery').first()).toBeVisible();
  });
});
