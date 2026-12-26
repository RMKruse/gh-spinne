# gh-spinne

A terminal tool that shows the GitHub tickets of the current repository as a web of links and as possible courses of work.

## Language

### Tickets

**Ticket**:
A GitHub issue of the current repository. Pull requests are not tickets.
_Avoid_: Issue, task, card

**Container**:
A ticket that has sub-tickets. It frames work and is never worked on directly.
_Avoid_: Epic, umbrella, parent

**Map**:
A container labelled `wayfinder:map`, whose sub-tickets are decisions on the way to one destination.
_Avoid_: Roadmap, plan

### Links

**Dependency**:
A link recorded in GitHub itself that says one ticket cannot start before another is closed. Only dependencies block.
_Avoid_: Relation, edge

**Blocker**:
The ticket at the start of a dependency, which must be closed first.
_Avoid_: Prerequisite, predecessor

**Frees**:
What a ticket does for the tickets that wait for it through dependencies, directly or through others. It frees *at once* those with no other open blocker, and *later* all the rest. Containers in between are passed through but not counted.
_Avoid_: Unlocks, unblocks

**Text link**:
A reference to another ticket that exists only in a ticket's text, even under a "Blocked by" heading. It never blocks.
_Avoid_: Soft dependency, mention

### State

**Ready**:
The state of an open ticket that has no open blocker, no assignee and no sub-tickets.
_Avoid_: Startable, available, unblocked

**In progress**:
The state of an open ticket that has an assignee.
_Avoid_: Claimed, active

### Views

**Flow**:
The view that orders open tickets by what is ready now and what each one frees next.
_Avoid_: Timeline, roadmap, graph

**Web**:
The view that puts one chosen ticket in the centre with its linked tickets around it.
_Avoid_: Network, graph, spider view
