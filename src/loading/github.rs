//! Asks GitHub for tickets and turns the answers into the tool's own ones. No other module sees
//! GitHub's names, pages or gaps.

use super::call::{self, Answer};
use crate::problem::Problem;
use crate::tickets::{Link, Name, Reason, Standing, SubTickets, Ticket};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::collections::HashSet;
use std::thread;
use std::time::Duration;

/// Without a new page for this long, there is no network.
pub const PATIENCE: Duration = Duration::from_secs(30);

/// Of more closed tickets than this, only the most recently changed ones are loaded.
const MOST_CLOSED: usize = 5_000;

const TICKETS: &str = "query Tickets($owner: String!, $name: String!, $states: [IssueState!], \
$since: DateTime, $order: IssueOrder!, $after: String, $size: Int!) {
  rateLimit { cost remaining resetAt }
  repository(owner: $owner, name: $name) {
    nameWithOwner hasIssuesEnabled parent { nameWithOwner }
    issues(first: $size, after: $after, states: $states, filterBy: { since: $since },
           orderBy: $order) {
      totalCount
      pageInfo { hasNextPage endCursor }
      nodes { ...Ticket }
    }
  }
}
";

const ONE: &str = "query One($owner: String!, $name: String!, $number: Int!) {
  repository(owner: $owner, name: $name) {
    nameWithOwner hasIssuesEnabled parent { nameWithOwner }
    issue(number: $number) { ...Ticket }
  }
}
";

const REST: &str = "query Rest($id: ID!, $blockedBy: String, $blocking: String, \
$withBlockedBy: Boolean!, $withBlocking: Boolean!) {
  node(id: $id) {
    ... on Issue {
      blockedBy(first: 50, after: $blockedBy) @include(if: $withBlockedBy) {
        totalCount pageInfo { hasNextPage endCursor } nodes { ...Ref }
      }
      blocking(first: 50, after: $blocking) @include(if: $withBlocking) {
        totalCount pageInfo { hasNextPage endCursor } nodes { ...Ref }
      }
    }
  }
}
";

const TICKET: &str = "fragment Ticket on Issue {
  id number title url body state stateReason createdAt updatedAt closedAt
  milestone { title }
  assignees(first: 10) { totalCount nodes { login } }
  labels(first: 100) { totalCount nodes { name } }
  parent { ...Ref }
  subIssuesSummary { total completed }
  subIssues(first: 100) { nodes { id } }
  issueDependenciesSummary { blockedBy }
  blockedBy(first: 50) { totalCount pageInfo { hasNextPage endCursor } nodes { ...Ref } }
  blocking(first: 50) { totalCount pageInfo { hasNextPage endCursor } nodes { ...Ref } }
}
";

const REF: &str = "fragment Ref on Issue {
  id number title state stateReason url repository { nameWithOwner }
}
";

type Call = dyn Fn(&str) -> Result<Answer, Problem> + Send + Sync;

pub struct GitHub {
    repo: String,
    call: Box<Call>,
}

/// All open tickets.
#[derive(Debug)]
pub struct Open {
    pub tickets: Vec<Ticket>,
    /// The name GitHub has for the repository. It differs if the repository was renamed.
    pub repo: String,
}

/// The closed tickets.
#[derive(Debug)]
pub struct AllClosed {
    pub tickets: Vec<Ticket>,
    pub older_left_out: bool,
    /// Every change up to this time is in it. Later ones may have been missed while loading.
    pub seen: String,
}

impl GitHub {
    /// Asks through `gh`.
    pub fn through_gh(repo: &str) -> Self {
        let asked = repo.to_owned();
        Self::new(repo, move |input| call::graphql(&asked, input, PATIENCE))
    }

    /// `call` hands a query to `gh` and returns what it says.
    pub fn new(
        repo: &str,
        call: impl Fn(&str) -> Result<Answer, Problem> + Send + Sync + 'static,
    ) -> Self {
        GitHub {
            repo: repo.into(),
            call: Box::new(call),
        }
    }

    /// All open tickets, from both ends of the list if they do not fit on one page. `progress` is
    /// told how many are there, and how many there will be.
    pub fn open(&self, progress: &dyn Fn(usize, usize)) -> Result<Open, Problem> {
        let mut oldest = Walk::new(self, "OPEN", None, "CREATED_AT", "ASC");
        let mut newest = Walk::new(self, "OPEN", None, "CREATED_AT", "DESC");
        oldest.next_page()?;
        progress(oldest.tickets.len(), oldest.total);
        meet(&mut oldest, &mut newest, progress)?;
        Ok(Open {
            repo: oldest.repo.clone(),
            tickets: join(oldest, newest),
        })
    }

    pub fn all_closed(&self) -> Result<AllClosed, Problem> {
        let mut oldest = Walk::new(self, "CLOSED", None, "CREATED_AT", "ASC");
        let mut newest = Walk::new(self, "CLOSED", None, "CREATED_AT", "DESC");
        both(&mut oldest, &mut newest)?;
        if oldest.total > MOST_CLOSED {
            return self.recently_closed();
        }
        let seen = oldest.newest_change().max(newest.newest_change());
        meet(&mut oldest, &mut newest, &|_, _| {})?;
        Ok(AllClosed {
            tickets: join(oldest, newest),
            older_left_out: false,
            seen,
        })
    }

    fn recently_closed(&self) -> Result<AllClosed, Problem> {
        let mut walk = Walk::new(self, "CLOSED", None, "UPDATED_AT", "DESC");
        walk.next_page()?;
        let seen = walk.newest_change();
        while !walk.is_done && walk.tickets.len() < MOST_CLOSED {
            walk.next_page()?;
        }
        let mut tickets = walk.tickets;
        tickets.truncate(MOST_CLOSED);
        Ok(AllClosed {
            tickets,
            older_left_out: true,
            seen,
        })
    }

    /// The closed tickets that changed at this time or later.
    pub fn closed_since(&self, since: &str) -> Result<Vec<Ticket>, Problem> {
        let since = (!since.is_empty()).then_some(since);
        // What changes while this runs moves to the end and is still found.
        let mut walk = Walk::new(self, "CLOSED", since, "UPDATED_AT", "ASC");
        while !walk.is_done {
            walk.next_page()?;
        }
        Ok(walk.tickets)
    }

    /// One ticket, or nothing if the number is no ticket here.
    pub fn one(&self, number: u64) -> Result<Option<Ticket>, Problem> {
        let variables = json!({
            "owner": self.owner(), "name": self.name(), "number": number,
        });
        let answer = self.ask(&[ONE, TICKET, REF], variables);
        let repository: Repository = match answer {
            Ok(data) => self.repository(data)?,
            Err(failure) => return Err(self.problem(failure)),
        };
        let repo = repository.name_with_owner;
        match repository.issue {
            // The number of a ticket that moved leads to its new place.
            Some(issue) if issue.number == number => {
                Ok(Some(self.complete(issue)?.into_ticket(&repo)))
            }
            _ => Ok(None),
        }
    }

    fn owner(&self) -> &str {
        self.repo.split('/').next().unwrap_or_default()
    }

    fn name(&self) -> &str {
        self.repo.split('/').nth(1).unwrap_or_default()
    }

    fn other(&self, message: String) -> Problem {
        Problem::Other {
            repo: self.repo.clone(),
            message,
        }
    }

    /// A failure that cannot be helped by asking for less.
    fn problem(&self, failure: Failure) -> Problem {
        match failure {
            Failure::TooExpensive(message) => self.other(message),
            Failure::Problem(problem) => problem,
        }
    }

    /// Asks for the rest of lists that were cut off.
    fn complete(&self, mut issue: Issue) -> Result<Issue, Problem> {
        while issue.blocked_by.is_cut_off() || issue.blocking.is_cut_off() {
            let variables = json!({
                "id": issue.id,
                "blockedBy": issue.blocked_by.page_info.end_cursor,
                "blocking": issue.blocking.page_info.end_cursor,
                "withBlockedBy": issue.blocked_by.is_cut_off(),
                "withBlocking": issue.blocking.is_cut_off(),
            });
            let rest: Rest = match self.ask(&[REST, REF], variables) {
                Ok(data) => self.read(data)?,
                Err(failure) => return Err(self.problem(failure)),
            };
            let node = rest.node.unwrap_or_default();
            issue.blocked_by.append(node.blocked_by);
            issue.blocking.append(node.blocking);
        }
        Ok(issue)
    }

    fn repository(&self, data: Value) -> Result<Repository, Problem> {
        let data: Data = self.read(data)?;
        let Some(repository) = data.repository else {
            return Err(self.other("GitHub sent an answer without the repository.".into()));
        };
        if !repository.has_issues_enabled {
            return Err(Problem::IssuesOff {
                repo: self.repo.clone(),
                fork_of: repository.parent.map(|parent| parent.name_with_owner),
            });
        }
        Ok(repository)
    }

    fn read<T: DeserializeOwned>(&self, data: Value) -> Result<T, Problem> {
        serde_json::from_value(data)
            .map_err(|error| self.other(format!("GitHub sent an unexpected answer: {error}")))
    }

    fn ask(&self, query: &[&str], variables: Value) -> Result<Value, Failure> {
        let input = json!({"query": query.concat(), "variables": variables});
        let answer = (self.call)(&input.to_string()).map_err(Failure::Problem)?;
        self.judge(answer)
    }

    /// `gh` ends with 1 on any error but still prints the data, so the output counts first.
    fn judge(&self, answer: Answer) -> Result<Value, Failure> {
        let repo = || self.repo.clone();
        let said = [&answer.error, &answer.output]
            .into_iter()
            .map(|text| text.trim())
            .find(|text| !text.is_empty())
            .unwrap_or("gh ended without an answer.")
            .to_owned();
        let response: Option<Response> = serde_json::from_str(&answer.output).ok();
        if let Some(response) = response
            && (response.data.is_some() || !response.errors.is_empty())
        {
            let has = |kind: &str| response.errors.iter().any(|error| error.kind == kind);
            let is_repository = |error: &GraphQlError| error.path == [json!("repository")];
            if has("RESOURCE_LIMITS_EXCEEDED") {
                return Err(Failure::TooExpensive(said));
            }
            let mut errors = response.errors.iter();
            if errors.any(|error| error.kind == "NOT_FOUND" && is_repository(error)) {
                return Err(Failure::Problem(Problem::RepoNotFound { repo: repo() }));
            }
            // A single thing you may not read, or that is not there, leaves the rest intact.
            let is_harmless = |error: &GraphQlError| {
                ["FORBIDDEN", "NOT_FOUND"].contains(&error.kind.as_str()) && error.path.len() > 1
            };
            return match response.data {
                Some(data) if response.errors.iter().all(is_harmless) => Ok(data),
                _ => Err(Failure::Problem(self.other(said))),
            };
        }
        let error = answer.error.to_lowercase();
        let problem = if answer.code == Some(4) || error.contains("http 401") {
            Problem::NotLoggedIn
        } else if NO_NETWORK.iter().any(|sign| error.contains(sign)) {
            Problem::NoNetwork { repo: repo() }
        } else {
            self.other(said)
        };
        Err(Failure::Problem(problem))
    }
}

/// How `gh` and the network code inside it word a missing connection.
const NO_NETWORK: [&str; 9] = [
    "error connecting to",
    "dial tcp",
    "no such host",
    "connection refused",
    "connection reset",
    "network is unreachable",
    "i/o timeout",
    "handshake timeout",
    "timeout awaiting",
];

enum Failure {
    /// GitHub gave up on this many tickets at once, and the data has holes.
    TooExpensive(String),
    Problem(Problem),
}

/// Goes through a list of tickets page by page.
struct Walk<'a> {
    github: &'a GitHub,
    states: &'static str,
    since: Option<&'a str>,
    field: &'static str,
    direction: &'static str,
    after: Option<String>,
    size: usize,
    tickets: Vec<Ticket>,
    /// How many tickets the whole list has.
    total: usize,
    repo: String,
    is_done: bool,
}

impl<'a> Walk<'a> {
    fn new(
        github: &'a GitHub,
        states: &'static str,
        since: Option<&'a str>,
        field: &'static str,
        direction: &'static str,
    ) -> Self {
        Walk {
            github,
            states,
            since,
            field,
            direction,
            after: None,
            size: 100,
            tickets: vec![],
            total: 0,
            repo: String::new(),
            is_done: false,
        }
    }

    fn next_page(&mut self) -> Result<(), Problem> {
        let github = self.github;
        let data = loop {
            let variables = json!({
                "owner": github.owner(), "name": github.name(), "states": [self.states],
                "since": self.since, "after": self.after, "size": self.size,
                "order": {"field": self.field, "direction": self.direction},
            });
            match github.ask(&[TICKETS, TICKET, REF], variables) {
                Ok(data) => break data,
                // The page has holes. The same place again, with fewer tickets.
                Err(Failure::TooExpensive(_)) if self.size > 25 => self.size /= 2,
                Err(failure) => return Err(github.problem(failure)),
            }
        };
        let repository = github.repository(data)?;
        let Some(page) = repository.issues else {
            return Err(github.other("GitHub sent an answer without tickets.".into()));
        };
        self.repo = repository.name_with_owner;
        for issue in page.nodes.into_iter().flatten() {
            let ticket = github.complete(issue)?.into_ticket(&self.repo);
            self.tickets.push(ticket);
        }
        self.total = page.total_count;
        self.after = page.page_info.end_cursor;
        self.is_done = !page.page_info.has_next_page;
        Ok(())
    }

    fn newest_change(&self) -> String {
        let changes = self.tickets.iter().map(|ticket| &ticket.updated_at);
        changes.max().cloned().unwrap_or_default()
    }
}

/// The next page of both at the same time.
fn both(one: &mut Walk, other: &mut Walk) -> Result<(), Problem> {
    thread::scope(|scope| {
        let other = scope.spawn(|| other.next_page());
        let one = one.next_page();
        one.and(other.join().expect("a panic ends the tool"))
    })
}

/// Continues from both ends until they meet.
fn meet(one: &mut Walk, other: &mut Walk, progress: &dyn Fn(usize, usize)) -> Result<(), Problem> {
    loop {
        let ids: HashSet<&str> = one
            .tickets
            .iter()
            .map(|ticket| ticket.id.as_str())
            .collect();
        let new = |ticket: &&Ticket| !ids.contains(ticket.id.as_str());
        let loaded = one.tickets.len() + other.tickets.iter().filter(new).count();
        let have_met = loaded < one.tickets.len() + other.tickets.len();
        let missing = one.total.max(other.total).saturating_sub(loaded);
        if one.is_done || other.is_done || have_met || missing == 0 {
            return Ok(());
        }
        if missing <= one.size {
            one.next_page()?;
        } else {
            both(one, other)?;
        }
        let ids: HashSet<&str> = one
            .tickets
            .iter()
            .chain(&other.tickets)
            .map(|t| t.id.as_str())
            .collect();
        progress(ids.len(), one.total);
    }
}

fn join(one: Walk, other: Walk) -> Vec<Ticket> {
    let mut tickets = one.tickets;
    tickets.extend(other.tickets);
    tickets
}

// ---------- the form GitHub uses ----------

#[derive(Deserialize)]
struct Response {
    data: Option<Value>,
    #[serde(default)]
    errors: Vec<GraphQlError>,
}

#[derive(Deserialize)]
struct GraphQlError {
    #[serde(default, rename = "type")]
    kind: String,
    #[serde(default)]
    path: Vec<Value>,
}

#[derive(Deserialize)]
struct Data {
    repository: Option<Repository>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Repository {
    name_with_owner: String,
    has_issues_enabled: bool,
    parent: Option<RepoName>,
    issues: Option<Page>,
    issue: Option<Issue>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RepoName {
    name_with_owner: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    total_count: usize,
    page_info: PageInfo,
    nodes: Vec<Option<Issue>>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PageInfo {
    has_next_page: bool,
    end_cursor: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Issue {
    id: String,
    number: u64,
    title: String,
    url: String,
    body: Option<String>,
    state: String,
    state_reason: Option<String>,
    updated_at: String,
    milestone: Option<Milestone>,
    assignees: List<Assignee>,
    labels: Option<List<Label>>,
    parent: Option<Ref>,
    sub_issues_summary: Summary,
    sub_issues: List<Id>,
    issue_dependencies_summary: DependencySummary,
    blocked_by: Dependencies,
    blocking: Dependencies,
}

#[derive(Deserialize)]
struct List<T> {
    nodes: Vec<Option<T>>,
}

#[derive(Deserialize)]
struct Milestone {
    title: String,
}

#[derive(Deserialize)]
struct Assignee {
    login: String,
}

#[derive(Deserialize)]
struct Label {
    name: String,
}

#[derive(Deserialize)]
struct Id {
    id: String,
}

#[derive(Deserialize)]
struct Summary {
    total: usize,
    completed: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DependencySummary {
    blocked_by: usize,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Dependencies {
    page_info: PageInfo,
    nodes: Vec<Option<Ref>>,
}

impl Dependencies {
    fn is_cut_off(&self) -> bool {
        self.page_info.has_next_page
    }

    fn append(&mut self, rest: Option<Dependencies>) {
        let rest = rest.unwrap_or_default();
        self.nodes.extend(rest.nodes);
        self.page_info = rest.page_info;
    }

    fn into_links(self, repo: &str) -> Vec<Link> {
        let nodes = self.nodes.into_iter().flatten();
        nodes.map(|node| node.into_link(repo)).collect()
    }
}

#[derive(Deserialize)]
struct Rest {
    node: Option<RestNode>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RestNode {
    blocked_by: Option<Dependencies>,
    blocking: Option<Dependencies>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Ref {
    number: u64,
    title: String,
    state: String,
    state_reason: Option<String>,
    url: String,
    repository: RepoName,
}

impl Ref {
    fn into_link(self, repo: &str) -> Link {
        let elsewhere = self.repository.name_with_owner;
        Link {
            name: Name {
                elsewhere: (!elsewhere.eq_ignore_ascii_case(repo)).then_some(elsewhere),
                number: self.number,
            },
            standing: standing(&self.state, self.state_reason.as_deref()),
            title: self.title,
            url: self.url,
        }
    }
}

impl Issue {
    /// `repo` is the name GitHub has for the repository of this ticket.
    fn into_ticket(self, repo: &str) -> Ticket {
        let labels = self.labels.map(|labels| labels.nodes).unwrap_or_default();
        Ticket {
            number: self.number,
            title: self.title,
            url: self.url,
            text: self.body.unwrap_or_default(),
            standing: standing(&self.state, self.state_reason.as_deref()),
            updated_at: self.updated_at,
            milestone: self.milestone.map(|milestone| milestone.title),
            assignees: (self.assignees.nodes.into_iter().flatten())
                .map(|assignee| assignee.login)
                .collect(),
            labels: labels
                .into_iter()
                .flatten()
                .map(|label| label.name)
                .collect(),
            container: self.parent.map(|parent| parent.into_link(repo)),
            sub_tickets: SubTickets {
                total: self.sub_issues_summary.total,
                closed: self.sub_issues_summary.completed,
                order: (self.sub_issues.nodes.into_iter().flatten())
                    .map(|sub| sub.id)
                    .collect(),
            },
            open_blockers: self.issue_dependencies_summary.blocked_by,
            blocked_by: self.blocked_by.into_links(repo),
            blocking: self.blocking.into_links(repo),
            id: self.id,
        }
    }
}

fn standing(state: &str, reason: Option<&str>) -> Standing {
    match (state, reason) {
        ("OPEN", _) => Standing::Open,
        (_, Some("NOT_PLANNED")) => Standing::Closed(Reason::NotPlanned),
        (_, Some("DUPLICATE")) => Standing::Closed(Reason::Duplicate),
        _ => Standing::Closed(Reason::Completed),
    }
}
