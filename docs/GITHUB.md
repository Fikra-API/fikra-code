# Tag `@fikra` on GitHub

Fikra Code can work inside your repository from a plain issue or pull request comment. This is the same shape as `@codex` and `@claude`: mention the bot, it runs, it replies.

## Why

Most of the time lost to an agent is the back and forth outside the repo. You copy a stack trace into a chat window, paste the fix back, then open a PR by hand. `@fikra` removes that loop. The task, the run and the result all live on the issue or PR where the work actually is.

## Setup (about two minutes)

1. Get a Fikra API key at <https://fikraapi.co.ke/code/plans>. The free tier needs no card.
2. In your repo, add the key as a secret named `FIKRA_API_KEY`:
   Settings, Secrets and variables, Actions, New repository secret.
3. Add this workflow as `.github/workflows/fikra.yml`:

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
```

4. Open an issue and comment `@fikra run the tests and fix what fails`. The agent runs and posts its transcript back on the issue.

## Talk to it

The text after `@fikra` is the prompt. Good ones are specific and verifiable:

- `@fikra the build fails on Node 22, find out why and open a fix`
- `@fikra add a test for the empty cart case in src/cart.py`
- `@fikra review this PR for null handling in the parser`

## Cost and privacy

The default model is `qwen3.8-27b` (paid, from your plan or wallet) because write and fix tasks need network access and a stronger model. Set `model: qwen3.8-27b-free` to use the capped free tier instead (3 days from first use, 200 requests and 2M tokens a day, and prompts on the free model are not used for training). Pricing is at <https://fikraapi.co.ke/code/pricing>.

## Use it on your own repos

The same setup works on any repository you own. Add the workflow, add `FIKRA_API_KEY`, and then on an issue or in a PR write:

```
@fikra the CI job fails on Node 22, find the cause and open a fix
```

The agent checks out the repo at the PR head, runs the task, and replies in the thread. That is the same loop `@codex` and `@claude` use, on your own key and your own budget.

## Security

The action runs only when the comment contains `@fikra`. It uses the workflow token, so scope it the way you scope any bot: fork pull requests do not receive your secrets, and you can restrict who may trigger it by adding a guard such as:

```yaml
    if: contains(github.event.comment.body, '@fikra') && contains(fromJSON('["OWNER","MEMBER","COLLABORATOR"]'), github.event.comment.author_association)
```
