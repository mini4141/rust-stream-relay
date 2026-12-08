import { expect, test } from "@playwright/test";

test("send 1,000 messages into relay A and see matching counters", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("heading", { name: "Rust Stream Relay" })).toBeVisible();
  const num = async (id: string) => Number((await page.getByTestId(id).innerText()).replace(/,/g, ""));
  await page.waitForSelector("main[data-loaded=\"1\"]"); // first SSE snapshot has arrived
  await page.waitForTimeout(1000);
  await expect(page.getByTestId("match")).toHaveText("idle");
  const [before, k0, r0] = [await num("a received"), await num("kafka"), await num("rabbitmq")];
  await page.getByRole("button", { name: /Send 1,000/ }).click();
  const after = before + 1000;
  await expect(page.getByTestId("a received")).toHaveText(after.toLocaleString("en-US"), { timeout: 60_000 });
  await expect(page.getByTestId("match")).toHaveText("counts match", { timeout: 60_000 });
  await expect(page.getByTestId("kafka")).toHaveText((k0 + 1000).toLocaleString("en-US"));
  await expect(page.getByTestId("rabbitmq")).toHaveText((r0 + 1000).toLocaleString("en-US"));
  if (process.env.SHOT) await page.screenshot({ path: process.env.SHOT, fullPage: true });
});
