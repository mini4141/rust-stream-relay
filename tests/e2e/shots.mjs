// Headless screenshots driven by a JSON spec: node shots.mjs spec.json outDir
// Items: {file, url, waitFor?, selector?, settleMs?} for a page, or {file, textFile, title} to render a text log as an image.
import fs from "node:fs";
import { chromium } from "@playwright/test";

const [specPath, outDir] = process.argv.slice(2);
const spec = JSON.parse(fs.readFileSync(specPath, "utf8"));
const exe = process.env.PW_CHANNEL === "" ? undefined : ["C:/Program Files/Google/Chrome/Application/chrome.exe", "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe"].find(fs.existsSync);
const browser = await chromium.launch({ executablePath: exe, headless: true });
const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
const esc = (s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;");
for (const s of spec) {
  if (s.textFile) {
    const text = fs.readFileSync(s.textFile, "utf8");
    await page.setContent(`<body style="margin:0;background:#0d1117"><div style="font:600 15px system-ui;color:#e6edf3;padding:14px 20px;background:#161b22;border-bottom:1px solid #30363d">${esc(s.title ?? s.file)}</div><pre style="margin:0;padding:16px 20px;font:13px/1.45 ui-monospace,Consolas,monospace;color:#c9d1d9;white-space:pre-wrap;word-break:break-all">${esc(text)}</pre></body>`);
  } else {
    await page.goto(s.url, { waitUntil: "domcontentloaded", timeout: 60000 });
    if (s.waitFor) await page.getByText(s.waitFor, { exact: false }).first().waitFor({ timeout: 45000 }).catch(() => console.error("wait failed:", s.file));
    await page.waitForTimeout(s.settleMs ?? 2500);
  }
  await page.screenshot({ path: `${outDir}/${s.file}`, fullPage: true });
  console.log("saved", s.file);
}
await browser.close();
