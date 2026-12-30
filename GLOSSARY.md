# gh-spinne

A terminal tool that shows the GitHub tickets of the current repository as a web of links and as possible courses of work.

## Language

### Tickets

**Ticket**:
A GitHub issue of the current repository. Pull requests are not tickets.
_Avoid_: Issue, task, card

**Container**:
A ticket that has sub-tickets. It frames their work and can only be worked on itself once all of them are closed.
_Avoid_: Epic, umbrella, parent

**Map**:
A container labelled `wayfinder:map`, whose sub-tickets are decisions on the way to one destination.
_Avoid_: Roadmap, plan

**Loose ticket**:
A ticket with no dependency, Container or sub-ticket in this repository. Text links do not count.
_Avoid_: Orphan, isolated ticket, single

**Island**:
Two or more tickets that hang together through dependencies or sub-tickets, with no such link to any other ticket of this repository. Text links do not count.
_Avoid_: Group, cluster, component

### Links

**Dependency**:
A link recorded in GitHub itself that says one ticket cannot start before another is closed. Only dependencies block.
_Avoid_: Relation, edge

**Blocker**:
The ticket at the start of a dependency, which must be closed first. It may belong to another repository.
_Avoid_: Prerequisite, predecessor

**Frees**:
What a ticket does for the tickets that wait for it through dependencies, directly or through others, and for its Container if it is the last open sub-ticket. It frees *at once* those that wait for nothing else, and *later* all the rest. Containers with other open sub-tickets are passed through but not counted. Tickets in a cycle, or behind one, never count, and neither do tickets in other repositories.
_Avoid_: Unlocks, unblocks

**Step**:
How far away a ticket is from being Ready: the length of the longest chain of open tickets in front of it, through dependencies and sub-tickets, whatever their state. A blocker in another repository, or one you cannot read, counts as one.
_Avoid_: Level, round, depth

**Text link**:
A reference to another ticket that exists only in a ticket's text, even under a "Blocked by" heading. It never blocks.
_Avoid_: Soft dependency, mention

### State

**Ready**:
The state of an open ticket that has no open blocker, no assignee and no open sub-tickets.
_Avoid_: Startable, available, unblocked

**In progress**:
The state of an open ticket that has an assignee and no open sub-tickets.
_Avoid_: Claimed, active

**Blocked**:
The state of an open ticket that has an open blocker, even one you cannot read, but no assignee and no open sub-tickets. A ticket in another state "has an open blocker" instead.
_Avoid_: Waiting, stuck

**Pretend closed**:
Treating an open ticket as closed in the display only, to see what it frees. Nothing changes on GitHub.
_Avoid_: Simulate, preview, what-if

### Contradictions

**Cycle**:
Open tickets that wait for each other in a ring, through dependencies or sub-tickets, so that none can become Ready.
_Avoid_: Loop, deadlock

**Hint**:
A remark on a ticket whose links or state contradict each other. It never changes the ticket's state.
_Avoid_: Warning, error

### Views

**Flow**:
The view that orders open tickets by what is ready now and what each one frees next.
_Avoid_: Timeline, roadmap, graph

**Web**:
The view that puts one chosen ticket in the centre with its linked tickets around it.
_Avoid_: Network, graph, spider view

**Graph**:
The view that shows all tickets at once as dots, placed by how they are linked.
_Avoid_: Overview, network, constellation, map

**Hub**:
One of the twelve tickets with the most links in the Graph, counting the dependencies and sub-tickets between visible dots. A loose ticket is never a hub.
_Avoid_: Centre, node

**Limit**:
Labels, a milestone or both that a ticket itself must have to be listed in the Flow. It never changes what a ticket frees.
_Avoid_: Filter, scope, narrowing
