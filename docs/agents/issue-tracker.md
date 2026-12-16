# Issue tracker: Linear

Issues and specs for this repo live in **Linear** under team **FSD app** (`DRA`), project **FSD MVP (v1)** (`https://linear.app/drawteam/project/fsd-mvp-v1-cc5724097c10`). Use the `linear_linear` MCP server tools for all operations.

## Conventions

- **Team & Project scope**: Always target team `DRA` (`FSD app`) and project `FSD MVP (v1)` unless the user specifies another project.
- **Create an issue**: Use `save_issue` with `team: "DRA"`, `project: "FSD MVP (v1)"`, `title`, `description`, and `labels`.
- **Read an issue**: Use `get_issue` (by issue ID like `DRA-12`) and `list_comments` to read comments.
- **List issues**: Use `list_issues` filtered by `team: "DRA"`, `project: "FSD MVP (v1)"`, and relevant `state` or `label`.
- **Make an issue a sub-issue of a parent**: Use `save_issue` with `parentId` set to the parent issue's ID.
- **Blocking**: Use Linear's native `blockedBy` / `blocks` relations via `save_issue`, or fall back to `Blocked by: DRA-<n>` at the top of the description when needed. A ticket is unblocked when all blockers are in a completed/canceled state.
- **Comment on an issue**: Use `save_comment` with `issueId` and `body`.
- **Apply / remove labels**: Use `save_issue` with updated `labels` (include existing labels you want to keep).
- **Close / complete**: Post a summary comment with `save_comment`, then update `state` via `save_issue` (e.g., `Done` or `Canceled`).

## When a skill says "publish to the issue tracker"

Create a Linear issue in team `DRA` (`FSD app`), project `FSD MVP (v1)` via `save_issue`.

## When a skill says "fetch the relevant ticket"

Read it with `get_issue` and `list_comments`.
