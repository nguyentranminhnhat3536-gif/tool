import { selectors } from '../config/selectors.js';

export const descriptor = {
  id: 'formSubmitter',
  name: 'Gửi biểu mẫu QA',
  description: 'Điền biểu mẫu thử nghiệm và xác minh trang báo gửi thành công.',
};

export async function run(page, _profile, taskConfig, helpers) {
  await helpers.fillFixtureFields(taskConfig);
  await helpers.step(() => page.locator(selectors.qa.submit).click());
  await helpers.step(() => page.locator(selectors.qa.success).waitFor({ state: 'visible' }));
}
