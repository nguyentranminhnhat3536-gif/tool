# CI workflow (optional)

The GitHub Actions workflow lives here because the default `gh` OAuth token
used during bootstrap may lack the `workflow` scope.

To enable CI on GitHub:

1. Re-authenticate: `gh auth refresh -s workflow -h github.com`
2. Move this file to `.github/workflows/ci.yml`
3. Commit and push

Or paste the YAML manually in the GitHub Actions UI.
