import { expect, test } from "@playwright/test";

test("send 1,000 messages into relay A and see matching counters", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("heading", { name: "Rust Stream Relay" })).toBeVisible();
  const before = Number((await page.getByTestId("a received").innerText()).replace(/,/g, ""));
  await page.getByRole("button", { name: /Send 1,000/ }).click();
  await expect(page.getByTestId("match")).toHaveText("counts match", { timeout: 60_000 });
  const after = Number((await page.getByTestId("a received").innerText()).replace(/,/g, ""));
  expect(after - before).toBe(1000);
  await expect(page.getByTestId("kafka")).toHaveText((after).toLocaleString("en-US"));
  await expect(page.getByTestId("rabbitmq")).toHaveText((after).toLocaleString("en-US"));
  if (process.env.SHOT) await page.screenshot({ path: process.env.SHOT, fullPage: true });
});
