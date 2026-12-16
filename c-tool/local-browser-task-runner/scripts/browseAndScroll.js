export const descriptor = {
  id: 'browseAndScroll',
  name: 'Duyệt và cuộn trang',
  description: 'Điền dữ liệu mẫu nếu có, sau đó cuộn và xác minh vị trí trang QA.',
};

export async function run(page, _profile, taskConfig, helpers) {
  await helpers.fillFixtureFields(taskConfig);
  await helpers.step(async () => {
    const previousPosition = await page.evaluate(() => window.scrollY);
    await helpers.humanScroll(page);
    await page.waitForFunction((before) => window.scrollY > before, previousPosition);
  });
}
