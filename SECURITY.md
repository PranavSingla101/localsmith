# Security

Localsmith is early software and a personal project. Nobody outside it has reviewed its security. The rules it enforces, and what it can't protect you from, are in [GUARDRAILS.md](GUARDRAILS.md).

## Reporting a problem

Please don't open a public issue for a security problem. On this repository's **Security** tab, choose **Report a vulnerability**. Only the maintainer sees it.

Helpful to include:

- What a model, file, web page or command could do that it shouldn't.
- The steps to repeat it, with made-up secrets only.
- Your macOS version, and the commit you built.

This is looked after by one person in spare time, so there's no promised reply time. Fixes go into `main`; there are no older versions to update.

## What counts

- Getting past an approval, a permission mode, the sandbox or the secret rules.
- Text in a file, web page or command output that makes the app do something you didn't allow.
- Losing or changing files in a way Undo should have prevented.

A model giving a wrong answer or writing poor code isn't a security problem. An ordinary issue is fine for that.
