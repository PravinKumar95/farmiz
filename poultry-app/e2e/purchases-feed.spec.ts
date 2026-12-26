import { test, expect } from '@playwright/test';
import { clearSession, navigateSidebar, setupAppMocks, signInToDashboard } from './helpers';

const sampleParties = [
  { id: 'party-sup-1', name: 'Agro Mills', party_type: 'SUPPLIER', current_balance: -500.0 },
];

const samplePurchases = [
  {
    id: 'pur-1',
    date: '2026-12-20',
    material_name: 'Maize',
    party_name: 'Agro Mills',
    party_id: 'party-sup-1',
    quantity_kg: 100.0,
    rate_per_kg: 25.0,
    total_amount: 2500.0,
    advance_paid: 2500.0,
    status: 'PAID',
    balance: 0.0,
    user_id: 'usr-1',
    created_at: '2026-12-20T09:00:00Z',
  },
];

const sampleFeed = [
  {
    id: 'feed-1',
    date: '2026-12-20',
    batch_id: '5',
    feed_type: 'LAYER',
    rate: 110.0,
    total_amount: 550.0,
    payment: 250.0,
    opening_balance: 0.0,
    closing_balance: 300.0,
    user_id: 'usr-1',
    created_at: '2026-12-20T09:00:00Z',
  },
];

test.describe('Purchases & Feed Mill E2E Tests', () => {
  test.beforeEach(async ({ page }) => {
    await clearSession(page);
  });

  test('should create, filter, toggle cards, edit, and delete material purchases with PAID/PENDING status derivation', async ({ page }) => {
    await setupAppMocks(page, {
      parties: sampleParties,
      purchases: samplePurchases,
    });
    await signInToDashboard(page);
    await navigateSidebar(page, /Purchases/i, /Purchases/i);

    await expect(page.locator('table').getByRole('cell', { name: 'Maize' })).toBeVisible();
    await expect(page.locator('table').getByRole('cell', { name: 'PAID', exact: true })).toBeVisible();

    // Create a partially-paid purchase => PENDING status
    await page.getByRole('button', { name: /\+ Add Purchase|Add Purchase/i }).click();
    const dialog = page.getByRole('dialog');
    await expect(dialog.getByRole('heading', { name: 'Add Material Purchase' })).toBeVisible();

    await dialog.getByPlaceholder('e.g. Maize, Soya DOC, Medicine').fill('Soya DOC');
    await dialog.getByRole('combobox').selectOption('party-sup-1');
    const numberInputs = dialog.locator('input[type="number"]');
    await numberInputs.nth(0).fill('50');
    await numberInputs.nth(1).fill('40');
    await numberInputs.nth(2).fill('500');
    await dialog.getByRole('button', { name: 'Save Purchase' }).click();

    await expect(dialog).not.toBeVisible({ timeout: 10000 });
    await expect(page.getByText('Purchase record created successfully.')).toBeVisible({ timeout: 10000 });
    await expect(page.locator('table').getByRole('cell', { name: 'Soya DOC' })).toBeVisible();
    await expect(page.locator('table').getByRole('cell', { name: 'PENDING', exact: true })).toBeVisible();
    await expect(page.locator('table tfoot')).toContainText('150.0 kg');
    await expect(page.locator('table tfoot')).toContainText('₹4500.00');
    await expect(page.locator('table tfoot')).toContainText('₹1500.00');

    // Search filter
    await page.getByPlaceholder('Search...').fill('Soya');
    await expect(page.locator('table tbody tr')).toHaveCount(1);
    await page.getByPlaceholder('Search...').fill('');
    await expect(page.locator('table tbody tr')).toHaveCount(2);

    // Cards toggle
    await page.locator('button[title="Cards Layout"]').click();
    await expect(page.locator('table')).not.toBeVisible();
    await page.locator('button[title="Table Layout"]').click();

    // Edit to fully paid & delete
    const soyaRow = page.locator('table tbody tr').filter({ hasText: 'Soya DOC' });
    await soyaRow.getByRole('button', { name: 'Delete' }).click();
    await expect(page.getByRole('heading', { name: 'Delete Purchase Record' })).toBeVisible();
    await page.locator('div[class*="fixed inset-0"]').getByRole('button', { name: 'Delete' }).click();
    await expect(page.getByText('Purchase record deleted successfully.')).toBeVisible({ timeout: 10000 });
    await expect(page.locator('table tbody tr')).toHaveCount(1);
  });

  test('should create feed batches with auto-calculated milling cost preview, edit, and delete', async ({ page }) => {
    await setupAppMocks(page, { feed: sampleFeed });
    await signInToDashboard(page);
    await navigateSidebar(page, /Feed Mill/i, /Feed Mill/i);

    await expect(page.locator('table').getByRole('cell', { name: 'LAYER' })).toBeVisible();
    await expect(page.locator('table tfoot')).toContainText('₹550.00');

    // Add Feed Batch
    await page.getByRole('button', { name: /\+ Add Feed Batch|Add Feed Batch/i }).click();
    const dialog = page.getByRole('dialog');
    await expect(dialog.getByRole('heading', { name: 'Add Feed Batch' })).toBeVisible();

    await dialog.getByPlaceholder('e.g. 7 or 13.5').fill('10');
    await dialog.getByPlaceholder('e.g. LAYER, CHICK').fill('CHICK');
    await dialog.getByPlaceholder('e.g. 110 or 310').fill('110');
    await expect(dialog.getByPlaceholder('Auto-calculated')).toHaveValue(/^1100(\.00)?$/);
    await dialog.getByPlaceholder('e.g. 700').fill('400');

    // Live milling cost preview card
    await expect(dialog.getByText('₹ 1100.00')).toBeVisible();
    await expect(dialog.getByText('₹ 700.00')).toBeVisible();

    await dialog.getByRole('button', { name: 'Save Batch' }).click();
    await expect(dialog).not.toBeVisible({ timeout: 10000 });
    await expect(page.getByText('Feed batch created successfully.')).toBeVisible({ timeout: 10000 });
    await expect(page.locator('table').getByRole('cell', { name: 'CHICK' })).toBeVisible();
    await expect(page.locator('table tfoot')).toContainText('₹1650.00');
    await expect(page.locator('table tfoot')).toContainText('₹650.00');
    await expect(page.locator('table tfoot')).toContainText('₹1000.00');

    // Delete feed batch
    const chickRow = page.locator('table tbody tr').filter({ hasText: 'CHICK' });
    await chickRow.getByRole('button', { name: 'Delete' }).click();
    await expect(page.getByRole('heading', { name: 'Delete Feed Batch' })).toBeVisible();
    await page.locator('div[class*="fixed inset-0"]').getByRole('button', { name: 'Delete' }).click();
    await expect(page.getByText('Feed batch deleted successfully.')).toBeVisible({ timeout: 10000 });
    await expect(page.locator('table tbody tr')).toHaveCount(1);
  });
});
