import { test, expect } from '@playwright/test';
import { clearSession, navigateSidebar, setupAppMocks, signInToDashboard } from './helpers';

const todayStr = new Date().toISOString().slice(0, 10);

const sampleEmployees = [
  { id: 'emp-1', name: 'Ramesh Kumar', role: 'Farm Worker', daily_wage: 500.0, current_balance: 0.0 },
];

const sampleLabor = [
  {
    id: 'lab-1',
    date: '2026-12-20',
    employee_name: 'Ramesh Kumar',
    employee_id: 'emp-1',
    attendance: 1.0,
    advance_given: 200.0,
  },
];

const sampleParties = [
  { id: 'cust-1', name: 'Sri Murugan Traders', party_type: 'CUSTOMER', current_balance: 1500.0 },
  { id: 'sup-1', name: 'Agro Mills', party_type: 'SUPPLIER', current_balance: -800.0 },
  { id: 'bak-1', name: 'Fresh Bakery', party_type: 'BAKERY', current_balance: 0.0 },
];

const sampleLedgers = {
  'cust-1': [
    {
      date: '2025-01-10',
      description: 'Egg Sale #101',
      charge: 1000.0,
      payment: 400.0,
      created_at: '2025-01-10T09:00:00Z',
    },
    {
      date: todayStr,
      description: 'Egg Sale #202',
      charge: 500.0,
      payment: 200.0,
      created_at: `${todayStr}T09:00:00Z`,
    },
  ],
};

test.describe('Labor Payroll & Parties Ledger E2E Tests', () => {
  test.beforeEach(async ({ page }) => {
    await clearSession(page);
  });

  test('should manage workers, log attendance/advances, and calculate monthly settlement payroll', async ({ page }) => {
    await setupAppMocks(page, {
      employees: sampleEmployees,
      labor: sampleLabor,
    });
    await signInToDashboard(page);
    await navigateSidebar(page, /Labor/i, /Labor/i);

    // 1. Add a new worker
    await page.getByRole('button', { name: /Manage Workers/i }).click();
    await expect(page.locator('table').getByRole('cell', { name: 'Ramesh Kumar' })).toBeVisible();
    await page.getByRole('button', { name: '+ Add Worker' }).click();
    const workerDialog = page.getByRole('dialog');
    await expect(workerDialog.getByRole('heading', { name: 'Add New Worker' })).toBeVisible();
    await workerDialog.getByPlaceholder('e.g. Ramesh Kumar').fill('Suresh Babu');
    await workerDialog.getByPlaceholder('e.g. Farm Worker, Shed Manager, Driver').fill('Driver');
    await workerDialog.locator('input[type="number"]').nth(0).fill('600');
    await workerDialog.getByRole('button', { name: 'Save Worker' }).click();
    await expect(workerDialog).not.toBeVisible({ timeout: 10000 });
    await expect(page.getByText('Worker added successfully.')).toBeVisible({ timeout: 10000 });

    // 2. Log daily attendance with advance exceeding earned wage (overpayment scenario)
    await page.getByRole('button', { name: /Daily Logs/i }).click();
    await page.getByRole('button', { name: /\+ Log Labor|Log Labor/i }).click();
    const laborDialog = page.getByRole('dialog');
    await expect(laborDialog.getByRole('heading', { name: 'Log Labor & Advance' })).toBeVisible();
    await laborDialog.getByRole('combobox').selectOption({ label: 'Suresh Babu (Driver)' });
    await laborDialog.locator('input[type="number"]').nth(0).fill('0.5');
    await laborDialog.locator('input[type="number"]').nth(1).fill('500');
    await laborDialog.getByRole('button', { name: 'Save Record' }).click();
    await expect(laborDialog).not.toBeVisible({ timeout: 10000 });
    await expect(page.getByText('Labor record logged successfully.')).toBeVisible({ timeout: 10000 });

    // 3. Verify Monthly Settlement payroll math
    await page.getByRole('button', { name: /Monthly Settlement/i }).click();
    const rameshRow = page.locator('table tbody tr').filter({ hasText: 'Ramesh Kumar' });
    await expect(rameshRow).toContainText('₹500.00'); // earned
    await expect(rameshRow).toContainText('₹200.00'); // advance
    await expect(rameshRow).toContainText('₹300.00'); // net
    await expect(rameshRow).toContainText('Payout Due');

    const sureshRow = page.locator('table tbody tr').filter({ hasText: 'Suresh Babu' });
    await expect(sureshRow).toContainText('₹300.00'); // 0.5 * 600
    await expect(sureshRow).toContainText('₹500.00'); // advance
    await expect(sureshRow).toContainText('₹-200.00'); // net overpayment
    await expect(sureshRow).toContainText('Advance Overpayment');
  });

  test('should manage parties, filter by type, and compute running ledger balance with opening balance brought forward', async ({ page }) => {
    await setupAppMocks(page, {
      parties: sampleParties,
      ledgers: sampleLedgers,
    });
    await signInToDashboard(page);
    await navigateSidebar(page, /Ledger/i, /Ledger/i);

    await expect(page.locator('table').getByText('₹ 1500.00 (Due)')).toBeVisible();
    await expect(page.locator('table').getByText('-₹ 800.00 (Payable)')).toBeVisible();

    // Filter tabs
    await page.getByRole('button', { name: 'Suppliers', exact: true }).click();
    await expect(page.locator('table tbody tr')).toHaveCount(1);
    await expect(page.locator('table').getByText('Agro Mills')).toBeVisible();

    await page.getByRole('button', { name: 'All', exact: true }).click();
    await expect(page.locator('table tbody tr')).toHaveCount(3);

    // Add a new party
    await page.getByRole('button', { name: /\+ Add Party|Add Party/i }).click();
    const dialog = page.getByRole('dialog');
    await expect(dialog.getByRole('heading', { name: 'Add New Party' })).toBeVisible();
    await dialog.getByPlaceholder('e.g. John Doe, Fresh Bakery').fill('Golden Eggs Mart');
    await dialog.getByRole('combobox').selectOption('CUSTOMER');
    await dialog.getByRole('button', { name: 'Save Party' }).click();
    await expect(dialog).not.toBeVisible({ timeout: 10000 });
    await expect(page.getByText('Party created successfully.')).toBeVisible({ timeout: 10000 });

    // Drill into Party Detail statement for Sri Murugan Traders
    await page.locator('table').getByRole('link', { name: /Sri Murugan Traders/ }).click();
    await expect(page.getByRole('heading', { name: 'Sri Murugan Traders' })).toBeVisible({ timeout: 15000 });

    // Full history running balance: 1000-400=600, then +500-200=900
    await expect(page.locator('table').getByText('₹ 600.00 (Due)')).toBeVisible();
    await expect(page.locator('table').getByText('₹ 900.00 (Due)')).toBeVisible();

    // Filter to Today => prior entry rolls into Opening Balance (Brought Forward)
    await page.getByRole('button', { name: 'Today', exact: true }).click();
    await expect(page.locator('table').getByText('Opening Balance (Brought Forward)')).toBeVisible();
    await expect(page.locator('table').getByText('₹ 600.00 (Due)')).toBeVisible();
    await expect(page.locator('table').getByText('Egg Sale #202')).toBeVisible();
    await expect(page.locator('table').getByText('Egg Sale #101')).not.toBeVisible();
  });
});
