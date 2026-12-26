# What GitHub returns about tickets and links, and what it costs

Research for [ticket #2](https://github.com/RMKruse/gh-spinne/issues/2), measured on 2026-12-26 with `gh` 2.108.0.

Claims are marked as one of:

- **Measured**: seen against the live API in `RMKruse/vennabers` (167 tickets), `RMKruse/mltpy` (294) and `RMKruse/GraphNAMLSS` (56).
- **Documented**: stated by GitHub, with a link.
- **Assumed**: my conclusion, not proven.

## Answer

1. **One GraphQL query returns everything both views need**: state, assignees, labels, parent, sub-ticket counts, dependencies in both directions and the text that text links are read from.
2. **Load open tickets first.** One request with all open tickets and their dependencies takes about 0.5 to 1.0 s and is enough for the Flow view. Closed tickets load at the same time from both ends of the list. All 294 tickets of `mltpy` take about 3 s, the 167 of `vennabers` about 1.5 to 2.3 s.
3. **Use pages of 100 tickets, with 50 entries for each dependency list.** Large pages are faster than small ones, and one page is far from the resource limit.
4. **Do not use `updatedAt` to find changed dependencies.** Neither adding or removing a dependency nor closing a blocker changes the blocked ticket's `updatedAt`. Each refresh should fetch all open tickets again, plus the closed tickets changed since the last refresh.
5. **Call `gh api graphql` as a subprocess.** It costs about 0.2 s more per request than a kept-open connection, and `gh-spinne` never has to handle a token.

## Recommended query

```graphql
query Tickets($owner: String!, $name: String!, $states: [IssueState!], $since: DateTime,
              $direction: OrderDirection!, $after: String) {
  rateLimit { cost remaining resetAt }
  repository(owner: $owner, name: $name) {
    issues(first: 100, after: $after, states: $states, filterBy: { since: $since },
           orderBy: { field: CREATED_AT, direction: $direction }) {
      totalCount
      pageInfo { hasNextPage endCursor }
      nodes { ...Ticket }
    }
  }
}
fragment Ticket on Issue {
  id number title url body state stateReason createdAt updatedAt closedAt
  assignees(first: 10) { totalCount nodes { login } }
  labels(first: 20) { totalCount nodes { name color } }
  parent { ...Ref }
  subIssuesSummary { total completed }
  issueDependenciesSummary { blockedBy totalBlockedBy blocking totalBlocking }
  blockedBy(first: 50) { totalCount pageInfo { hasNextPage endCursor } nodes { ...Ref } }
  blocking(first: 50) { totalCount pageInfo { hasNextPage endCursor } nodes { ...Ref } }
}
fragment Ref on Issue { id number title state url repository { nameWithOwner } }
```

This exact query was run through `gh api graphql --input -` against all three repositories. It costs 4 points per page.

**First load**

1. Send three requests at once: `states: [OPEN]`, `states: [CLOSED]` ascending, and `states: [CLOSED]` descending.
2. Draw Flow as soon as the open tickets arrive.
3. If there are more than 200 closed tickets, continue from both cursors until the two halves meet. Merge by `id` and keep the entry with the newer `updatedAt`.

**Refresh**

1. Fetch all open tickets again and replace the old set.
2. Fetch `states: [CLOSED]` with `since` set to the newest `updatedAt` already seen. Use that value and not the local clock.
3. A ticket that was open and is now in neither result was deleted or moved to another repository (assumed). Drop it.
4. Offer a full reload by key. Only that finds dependencies changed between two closed tickets, and deleted closed tickets.

## Which fields cover what

Read from the live schema by introspection. The same fields are in the [GraphQL reference for `Issue`](https://docs.github.com/en/graphql/reference/issues#object-issue).

| Needed | Field | Notes |
| --- | --- | --- |
| State | `state`, `stateReason`, `closedAt` | `stateReason` is `COMPLETED`, `NOT_PLANNED`, `DUPLICATE` or `REOPENED`. |
| Assignees | `assignees(first: 10)` | A ticket has [at most 10](https://docs.github.com/en/issues/tracking-your-work-with-issues/using-issues/assigning-issues-and-pull-requests-to-other-github-users), so this list is never cut off (documented). `assignedActors` also covers bots. |
| Labels | `labels(first: 20)` | The test data has at most 5 per ticket. |
| Parent | `parent` | One ticket or null. |
| Sub-tickets | `subIssuesSummary`, `subIssues` | `total > 0` marks a container. |
| Dependencies | `blockedBy`, `blocking` | Lists of tickets. Each entry carries its own `state` and `repository`. |
| Number of blockers | `issueDependenciesSummary` | `blockedBy` counts open blockers, `totalBlockedBy` counts all. |
| Text links | `body` | GitHub has no field for links that exist only in text. |

Measured in all three repositories:

- `issueDependenciesSummary.blockedBy` equals the number of open entries in `blockedBy`. It cannot decide Ready on its own, because it can lag behind the list (see [Tested in throwaway repositories](#tested-in-throwaway-repositories)).
- `blockedBy` and `blocking` are exact mirrors inside one repository. `blocking` is still needed for tickets in other repositories.
- `parent` read from the children gives the same links as `subIssues`. The query can therefore leave out the `subIssues` list. If `subIssuesSummary.total` is larger than the number of known children after a full load, fetch `subIssues(first: 100)` for that one ticket.

**Blockers in other repositories.** The schema allows them: an entry in `blockedBy` is a full `Issue` with its own `repository`, and [`gh` asks for that field too](https://github.com/cli/cli/blob/v2.108.0/api/query_builder.go#L457). None of the three repositories has such a link, but a test confirmed it (see [Tested in throwaway repositories](#tested-in-throwaway-repositories)).

REST offers the same data. The [issue list](https://docs.github.com/en/rest/issues/issues#list-repository-issues) returns counts of dependencies, but the blockers themselves need [one request per ticket](https://docs.github.com/en/rest/issues/issue-dependencies). It also mixes pull requests into the list.

## Page size and time

### Pages (measured, `mltpy`, 294 tickets)

Total time for loading all tickets one page after another, with `blockedBy`, `blocking`, `subIssues` and `body`:

| Tickets per page | Requests | Points | Nested 10 | Nested 20 | Nested 50 | Nested 100 |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 25 | 12 | 12 | 9.2 s | 8.9 s | 9.4 s | 9.2 s |
| 50 | 6 | 18 | 6.2 s | 6.1 s | 5.8 s | 6.5 s |
| 100 | 3 | 15 | 4.9 s | 4.5 s | 4.2 s | 4.3 s |

One run each, two running side by side. The size of the nested lists made no visible difference, and no request failed. 100 is the [largest page GitHub allows](https://docs.github.com/en/graphql/overview/rate-limits-and-query-limits-for-the-graphql-api#node-limit) (documented).

### Ways to load faster (measured)

Median of three runs with pages of 100, on open connections:

| Way | `mltpy` | `vennabers` | Requests (`mltpy`) |
| --- | ---: | ---: | --- |
| One page after another | 3.9 s | 2.3 s | 3 |
| Both ends at once | 3.0 s | 1.4 s | 3 |
| Collect cursors first, then all pages at once | 3.2 s | 2.5 s (one run) | 6 |
| REST pages at once, then dependencies by GraphQL | 3.0 s | 2.3 s | 9, about 4.6 MB |
| **Open first, closed from both ends** | **2.9 s** | **1.3 s** | 4 |

In the last row the open tickets were there after 0.5 to 0.6 s (`mltpy`) and 0.6 to 0.7 s (`vennabers`). The same way through `gh` as a subprocess:

| Repository | Open tickets | Everything | Points |
| --- | ---: | ---: | ---: |
| `mltpy` | 0.75 to 0.85 s | 2.9 to 3.2 s | 16 |
| `vennabers` | 0.8 to 1.0 s | 1.5 to 2.3 s | 12 |
| `GraphNAMLSS` | 0.65 to 0.8 s | 0.85 to 1.3 s | 12 |

GitHub [advises against parallel requests](https://docs.github.com/en/rest/using-the-rest-api/best-practices-for-using-the-rest-api#avoid-concurrent-requests) and [allows up to 100](https://docs.github.com/en/graphql/overview/rate-limits-and-query-limits-for-the-graphql-api#secondary-rate-limits) (documented). Three short ones at start-up are a small, deliberate exception.

A repository with 1,000 closed tickets would need about 7 s for everything, while Flow would still appear first (assumed: 5 rounds of two pages at about 1.4 s).

## Where "Resource limits for this query exceeded" begins

GitHub [documents the limit but not its size](https://docs.github.com/en/graphql/overview/rate-limits-and-query-limits-for-the-graphql-api#other-resource-limits), and [says so on purpose](https://github.blog/changelog/2025-09-01-graphql-api-resource-limits/). To reach it, I put several pages of 100 into one request.

| Ticket lists asked for per ticket | Passed with | Failed with |
| --- | ---: | ---: |
| `blockedBy`, `blocking`, `subIssues` | 294 tickets | 394 tickets |
| `blockedBy`, `subIssues` | not tested below 517 | 517 tickets |
| `blockedBy`, `blocking` | 517 tickets | not reached |
| `blockedBy` only | 1,034 tickets | not reached |
| `subIssues` only | 1,034 tickets | not reached |
| No ticket lists | 1,551 tickets | not reached |

- **What matters is the number of tickets times the number of nested ticket lists.** The requested list size does not matter: 394 tickets failed with lists of 10 and with lists of 50. Leaving out `body` or `totalCount` did not help either.
- **The documented node count does not predict it.** A query with 99,300 possible nodes passed and one with 24,400 failed. The [documented maximum](https://docs.github.com/en/graphql/overview/rate-limits-and-query-limits-for-the-graphql-api#node-limit) is 500,000.
- **One page of 100 is safe here**, with at least a threefold margin. That also explains the failure during charting: many repositories with 100 tickets each in one query.
- **Densely linked tickets:** the ticket with 34 blockers, requested 100 times in one query, passed in 2.3 s. This is weak evidence, because GitHub may reuse data for the same ticket.

### The error arrives with partial data (measured)

- The HTTP status is 200, and `errors[].type` is `RESOURCE_LIMITS_EXCEEDED`.
- With 394 tickets, 371 came back as `null`. Of the other 23, 10 had `null` entries inside their nested lists.
- `totalCount` and `pageInfo` of the outer list were still filled in, so a program that ignores `errors` would carry on with holes.

**Rule:** if `errors` contains this type, throw the whole page away and ask again from the same cursor with half the page size (100, 50, 25).

## Nested lists that are cut off

- **Dependencies:** GitHub allows [up to 50 per relationship type](https://github.blog/changelog/2025-08-21-dependencies-on-issues/) (documented), so `first: 50` should never be cut off. `gh` itself [uses 50 for dependencies and 100 for sub-tickets](https://github.com/cli/cli/blob/v2.108.0/api/query_builder.go#L453-L459). The largest list in the test data has 34 blockers.
- **Sub-tickets:** [up to 100 per parent](https://docs.github.com/en/issues/tracking-your-work-with-issues/using-issues/adding-sub-issues) (documented). The largest in the test data has 93.
- **Noticing it:** `pageInfo.hasNextPage` is true, and `totalCount` is larger than the number of entries.
- **Completing it:** ask for the ticket again with `node(id: …) { … on Issue { blockedBy(first: 50, after: …) } }`. Several tickets fit into one request.

Measured: with `first: 10`, two tickets of `vennabers` were cut off (34 and 12 blockers). One request completed both in 0.36 s for 1 point.

A blocker you are not allowed to see does not show up this way: `totalCount` leaves it out as well. Compare `issueDependenciesSummary.blockedBy` with the open entries instead (see [Tested in throwaway repositories](#tested-in-throwaway-repositories)).

## Fetching only what changed

**`since` works, but not for dependencies.** `filterBy: { since: … }` returns tickets updated at or after a time. The boundary is included (measured, and stated in the schema).

**Adding a dependency does not change `updatedAt`.** I compared the time of every timeline event with the ticket's `updatedAt`. GitHub does not document this behaviour, but the data is clear:

| Event | Events later than the ticket's `updatedAt` | Tickets |
| --- | ---: | ---: |
| Blocker added (`BLOCKED_BY_ADDED_EVENT`) | 58 | 23 |
| Now blocks another (`BLOCKING_ADDED_EVENT`) | 40 | 22 |
| Parent added | 19 | 19 |
| Parent removed | 3 | 3 |
| Mentioned from another ticket | 463 | 200 |
| Closed, reopened, labelled, assigned, renamed, milestone, comment | 0 | 0 |

- Example: ticket 108 of `vennabers` got a blocker on 2026-12-25 at 13:58, and its `updatedAt` still says 2026-12-22.
- Another project found the same with [an automated test against GitHub](https://github.com/tibbe/linewright/issues/1726) (third party).
- Closing a blocker changes the blocker's `updatedAt` but not that of the blocked ticket: 25 dependencies on 16 tickets have a blocker that was closed after the blocked ticket's `updatedAt` (measured).
- The comparison ignores differences of up to 5 seconds and reads the last 40 events of each ticket. Nine tickets have more.

**What a refresh costs (measured)**

| Request | Time | Points |
| --- | ---: | ---: |
| All open tickets with dependencies | 0.5 to 1.0 s | 4 |
| Closed tickets since a time | 0.2 to 0.4 s | 4 |
| Only the newest `updatedAt` and the counts | 0.3 s | 1 |
| REST list of open tickets, unchanged (`304`) | 0.5 to 0.65 s | 0 |

- The 1-point check is not enough to skip a refresh, because it misses new dependencies.
- The REST check is free of [rate limit cost](https://docs.github.com/en/rest/using-the-rest-api/best-practices-for-using-the-rest-api#use-conditional-requests) (documented) but no faster than fetching the open tickets.

**Rate limit.** A user has [5,000 points per hour](https://docs.github.com/en/graphql/overview/rate-limits-and-query-limits-for-the-graphql-api#primary-rate-limit) (documented), shared by every tool that uses the same login. A refresh every minute uses 480 of them. During the measurements, `remaining` jumped between two different counts from one response to the next, so treat it as a hint and not as an exact number.

## Reaching the API from Rust

| | `gh api graphql` as a subprocess | Token from `gh auth token`, own HTTP client |
| --- | --- | --- |
| Time for the same small query (median of 8) | 0.54 s | 0.52 s first request, 0.37 s after that |
| Extra start-up time | 0.02 s per call | 0.04 s once |
| Token inside `gh-spinne` | never | yes |
| Login, key store, other hosts | done by `gh` | partly rebuilt |
| Extra Rust dependencies | JSON only | HTTP and TLS as well |

**Recommendation: the subprocess.** Version 1 sends three or four requests per load, so the gain from an open connection is about 0.2 s before Flow appears. Keep the call behind one function, so that it can be replaced later.

Details that matter for the build:

- **Which `gh`:** use the path in `GH_PATH`, which [`gh` sets for extensions](https://github.com/cli/cli/blob/v2.108.0/pkg/cmd/extension/manager.go#L134) (documented in the source). Fall back to `gh` on the `PATH`, as [GitHub's own Go library does](https://github.com/cli/go-gh/blob/0ffb6537d8fd07d107560ab33d094c415ed06a5e/pkg/auth/auth.go#L36). `gh` passes it on [since version 2.101.0](https://github.com/cli/cli/pull/14282), so older versions do not set it.
- **Input:** send the query and variables as JSON through `--input -`.
- **Errors:** `gh api` ends with exit code 1 if the response contains any GraphQL error, but still prints the partial data to standard output (measured). Read the output before judging the exit code.
- **Not `--paginate`:** it requests pages [one after another](https://cli.github.com/manual/gh_api) (documented).
- **Not `gh issue list --json`:** it returned all 294 tickets with dependencies in 4.1 s, but gives no control over paging or partial results (measured, one run).
- **Do not kill it quickly:** [stopping `gh auth token` during a token refresh can lose the login](https://github.com/cli/cli/blob/v2.108.0/pkg/cmd/auth/token/token.go#L41-L44) (documented). The same may apply to `gh api` (assumed), so use a generous timeout.
- **Permissions:** the query worked with the scopes `repo` and `read:org`. Project board fields need `read:project` (measured), but version 1 leaves boards out.

## Tested in throwaway repositories

Measured on 2026-12-26 for [ticket #6](https://github.com/RMKruse/gh-spinne/issues/6), in one public and one private repository made for this. Each case ran once.

- **Cycles:** GitHub refuses a ticket that blocks itself, and two tickets that block each other, even if one of them is closed. It accepts a ring of three. It also accepts a sub-ticket that is blocked by its own parent, directly or through another ticket.
- **A blocker in a repository you can read** is an ordinary entry in `blockedBy`, with its own `repository`.
- **A blocker in a repository you cannot read** is missing from `blockedBy`, and `totalCount` is 0. `issueDependenciesSummary.blockedBy` still says 1, so the difference shows that it exists. This was read through GraphQL with the token of a GitHub Actions job. REST without a login said 0 in both places.
- **The summary can lag:** right after a blocker was added, the list had it and the summary still said 0. A later read said 1. So a ticket is blocked if either of them says so.
- **Removing a dependency does not change `updatedAt`**, read again 5 seconds later. Adding it did not either.

## What stays unsettled

1. **Does the REST `ETag` change when only a dependency changes?** The recommendation does not use it.
2. **Where exactly is the resource limit?** GitHub keeps it private and can change it. The halving rule is there for that reason.

## How it was measured

- Direct requests used one HTTPS client with connections kept open. Subprocess times include starting `gh`.
- Everything ran on one afternoon from one place. Expect single requests to vary by about half a second.
- Nothing was written to any of the test repositories.
