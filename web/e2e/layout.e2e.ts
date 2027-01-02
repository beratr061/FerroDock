import { expect, test, type Page } from "@playwright/test";

const PROJECT_TABS = ["services", "environments", "variables", "settings"];
const DATABASE_TABS = ["overview", "logs", "backups", "settings"];
const APPLICATION_TABS = ["deployments", "logs", "monitoring", "environment", "domains", "storage", "settings"];

interface Named {
  id: string;
}

async function ids(page: Page, path: string): Promise<string[]> {
  const response = await page.request.get(path);
  expect(response.ok()).toBeTruthy();
  return ((await response.json()) as Named[]).map((item) => item.id);
}

async function populatedProject(page: Page): Promise<{ project: string; application: string; database: string }> {
  for (const project of await ids(page, "/api/v1/projects")) {
    const [application] = await ids(page, `/api/v1/projects/${project}/applications`);
    const [database] = await ids(page, `/api/v1/projects/${project}/databases`);
    if (application && database) {
      return { project, application, database };
    }
  }
  throw new Error("no project with an application and a database; run the flow tests first");
}

async function expectNoSidewaysScroll(page: Page, path: string): Promise<void> {
  await page.goto(path);
  await page.waitForLoadState("networkidle");
  const overflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
  expect(overflow, `${path} is wider than the screen`).toBeLessThanOrEqual(0);
}

test("pages fit the screen", async ({ page }) => {
  const { project: projectId, application: applicationId, database: databaseId } = await populatedProject(page);
  const paths = [
    "/",
    "/projects",
    ...PROJECT_TABS.map((tab) => `/projects/${projectId}?tab=${tab}`),
    ...DATABASE_TABS.map((tab) => `/databases/${databaseId}?tab=${tab}`),
    "/servers",
    "/settings/account",
    "/settings/registries",
    "/settings/storage",
    "/settings/team",
    ...APPLICATION_TABS.map((tab) => `/applications/${applicationId}?tab=${tab}`),
  ];
  for (const path of paths) {
    await expectNoSidewaysScroll(page, path);
  }
});

const SHELL_WIDTHS = [375, 820, 1440];

async function joinSecondOrganization(page: Page): Promise<void> {
  await page.route("**/api/v1/auth/me", async (route) => {
    const response = await route.fetch();
    const user = (await response.json()) as { memberships: object[] };
    const second = { ...user.memberships[0], organization_id: "second", organization_name: "Second team" };
    await route.fulfill({ response, json: { ...user, memberships: [...user.memberships, second] } });
  });
}

test("signing out and switching organization work at every width", async ({ page }) => {
  await joinSecondOrganization(page);
  for (const width of SHELL_WIDTHS) {
    await page.setViewportSize({ width, height: 900 });
    await expectNoSidewaysScroll(page, "/projects");
    await expect(page.getByRole("button", { name: "Sign out" }).filter({ visible: true })).toHaveCount(1);
    const organization = page.getByRole("combobox", { name: "Organization" }).filter({ visible: true });
    await expect(organization).toHaveCount(1);
    await organization.click();
    await expect(page.getByRole("option", { name: "Second team" })).toBeVisible();
    await page.keyboard.press("Escape");
  }
});
