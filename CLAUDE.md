# CLAUDE.md

`gh-spinne` is a `gh` extension, written in Rust with Ratatui, that shows a
repository's GitHub tickets in the terminal. The project is in planning: the open
`wayfinder:map` issue holds the destination, the decisions so far and what is
still unclear. Read it before proposing or building anything.

Code, documentation, tickets and the interface are in English.

## Agent skills

### Issue tracker

Issues and specs live as GitHub issues in this repository. See `docs/agents/issue-tracker.md`.

### Triage labels

The five standard triage roles, with two labels renamed: `ready-for-agent` is
`up-for-grabs` here (a human or an agent can start) and `ready-for-human` is
`needs-maintainer`. See `docs/agents/triage-labels.md`.

### Domain docs

The repository uses a single-context domain model in `GLOSSARY.md`. If a skill
asks for `CONTEXT.md`, use `GLOSSARY.md` instead and do not create a second
file. See `docs/agents/domain.md`.
