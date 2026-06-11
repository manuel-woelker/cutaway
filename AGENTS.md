# AGENTS.md

This file provides guidance to human developers and AI agents when working with code in this repository.

## What is Cutaway?

`cutaway` is a Rust project for inspecting the inner workings of software systems.
The goal is to make live systems easier to understand by extracting structure, configuration, runtime behavior, and operational signals from the actual running system.

All developer documentation should be written in English.

## What is the tech stack?

- Implementation language: Rust
- Project layout: Cargo workspace
- Initial crate: `crates/cutaway`

Prefer straightforward Rust code with explicit names and small files.
Avoid abstractions until they remove real duplication or make a boundary clearer.

## How should documentation be handled?

Consult `docs/PLANS.md` when creating, updating, or completing plan documents in `docs/plans`.

When writing documentation, prefer headings phrased as questions.
This makes the document easier to scan and keeps each section focused on answering something concrete.

## How should tests be handled?

Features should be automatically tested.
Prefer colocated tests for narrow unit behavior and integration tests when behavior crosses crate or API boundaries.

Use data-driven tests when they reduce repetition.
Prefer black-box testing for public behavior.

## How should checks be run?

When completing a unit of work, run:

```bash
nao check
```

If `nao` is unavailable, run:

```bash
./scripts/check-code.sh
```

## How should commits be written?

Commit messages should use Conventional Commits, for example:

```text
feat(core): Add component graph model
```

Below the first line, include detail about the changes made.

Important:

- Append all user prompts included in the commit to the commit message body under a `User Prompts:` section.
- Include the agent model identifier used for the commit in a `Model:` section.
- Always run `git add` and `git commit` as separate commands.
- Never push code or ask to push code.

Use `git commit -F -` with heredoc syntax for multiline commit messages.

## How should files be organized?

Prefer small source files.
If a module grows beyond a narrow responsibility, split it.

Keep `lib.rs` focused on crate-level documentation and module declarations.
