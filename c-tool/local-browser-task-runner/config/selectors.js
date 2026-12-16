export const selectors = Object.freeze({
  qa: Object.freeze({
    content: '#qa-content',
    media: '#qa-media',
    form: '#qa-form',
    submit: '#qa-submit',
    success: '#qa-success',
    stopLink: (path) => `a[href="${path}"]`,
  }),
});
