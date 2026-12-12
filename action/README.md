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
          # model: deepseek-v4.1-flash-free   # default, free
          # model: deepseek-v4.1-flash        # paid, for harder fix tasks
```

Add `FIKRA_API_KEY` as a repository secret. The free tier needs no card; paid
models draw from a plan or wallet. Pricing: https://fikraapi.co.ke/code/pricing

## What happens on a mention

1. The action registers the run with the Fikra API and gets a short link back.
2. The agent runs on the free route, or on the key you supplied.
3. The reply is that link, not the transcript, so the thread stays readable.

The link opens `/r/<id>`: the run, its model, its result. There is one button on
that page, and it asks for a GitHub sign-in. That sign-in is how repository
rules get set, and it is the only time an email is captured.

Set `run-secret: ${{ secrets.CLOUD_RUNNER_SECRET }}` to enable the link. Without
it the action falls back to posting the log, which still works but wastes the
mention.

## Cost

The default model is `deepseek-v4.1-flash-free`, the free route (200 requests and
2M tokens a day per machine, no card). It is the cheapest way to try `@fikra` on
a public repo. For harder write-and-fix tasks set `model: deepseek-v4.1-flash`,
which bills per token from your plan or wallet.
