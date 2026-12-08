# Fikra Code GitHub Action (`@fikra`)

Mention `@fikra` on an issue or pull request and the agent runs there, then
comments its result back. This is the GitHub-side wedge: it puts Fikra Code in
the review loop, the same surface where `@codex` and `@claude` live.

```yaml
name: fikra
on:
  issue_comment:
    types: [created]
permissions:
  contents: write
  pull-requests: write
  issues: write
jobs:
  agent:
    if: contains(github.event.comment.body, '@fikra')
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: Fikra-API/fikra-code/action@main
        with:
          api-key: ${{ secrets.FIKRA_API_KEY }}
          prompt: ${{ github.event.comment.body }}
          # model: qwen3.8-27b        # default; qwen3.8-27b-free for the capped free tier
```

Add `FIKRA_API_KEY` as a repository secret. The free tier needs no card; paid
models draw from a plan or wallet. Pricing: https://fikraapi.co.ke/code/pricing

## Cost

The default model is `qwen3.8-27b` (paid, draws from your plan or wallet) because
write and fix tasks need network access and a stronger model. Set
`model: qwen3.8-27b-free` for the capped free tier (3 days from first use,
200 requests and 2M tokens a day).
