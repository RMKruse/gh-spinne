//! A made-up GitHub for the checks. It answers the tool's own queries from a list of tickets, in
//! the form GitHub uses.

use super::call::Answer;
use crate::problem::Problem;
use crate::tickets::{Link, Reason, Standing, Ticket};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

pub const REPO: &str = "owner/repo";

#[derive(Clone)]
pub struct FakeGitHub {
    nodes: Arc<Mutex<Vec<Value>>>,
    repo: String,
    /// The variables of every request so far.
    pub asked: Arc<Mutex<Vec<Value>>>,
    /// Pages larger than this fail, as if they cost too much.
    pub largest_page: usize,
}

impl FakeGitHub {
    pub fn new(tickets: &[Ticket]) -> Self {
        Self::with_nodes(REPO, tickets.iter().map(node).collect())
    }

    /// Serves tickets in the form GitHub sent them.
    pub fn with_nodes(repo: &str, nodes: Vec<Value>) -> Self {
        FakeGitHub {
            nodes: Arc::new(Mutex::new(nodes)),
            repo: repo.into(),
            asked: Arc::default(),
            largest_page: 100,
        }
    }

    /// The recording of `vennabers`.
    pub fn vennabers() -> Self {
        let pages = std::fs::read_dir(super::live_tests::RECORDING).unwrap();
        let nodes = pages.flat_map(|page| {
            let text = std::fs::read_to_string(page.unwrap().path()).unwrap();
            let mut page: Value = serde_json::from_str(&text).unwrap();
            let nodes = page["data"]["repository"]["issues"]["nodes"].take();
            serde_json::from_value::<Vec<Value>>(nodes).unwrap()
        });
        Self::with_nodes("RMKruse/vennabers", nodes.collect())
    }

    pub fn replace(&self, tickets: &[Ticket]) {
        *self.nodes.lock().unwrap() = tickets.iter().map(node).collect();
    }

    pub fn answer(&self, input: &str) -> Result<Answer, Problem> {
        let request: Value = serde_json::from_str(input).unwrap();
        let query = request["query"].as_str().unwrap();
        let variables = &request["variables"];
        self.asked.lock().unwrap().push(variables.clone());
        let nodes = self.nodes.lock().unwrap();
        if query.starts_with("query One") {
            let found = nodes
                .iter()
                .find(|node| node["number"] == variables["number"]);
            return Ok(match found {
                Some(node) => self.ok("issue", node.clone()),
                None => failed(
                    json!({"repository": {"nameWithOwner": self.repo, "hasIssuesEnabled": true, "issue": null}}),
                    json!({"type": "NOT_FOUND", "path": ["repository", "issue"],
                        "message": "Could not resolve to an Issue with the number of 7."}),
                ),
            });
        }
        let size = variables["size"].as_u64().unwrap() as usize;
        if size > self.largest_page {
            return Ok(too_expensive());
        }
        let text = |node: &Value, field: &str| node[field].as_str().unwrap().to_owned();
        let states = variables["states"].as_array().unwrap();
        let mut matching: Vec<&Value> = nodes
            .iter()
            .filter(|node| states.contains(&node["state"]))
            .filter(|node| {
                let since = variables["since"].as_str();
                since.is_none_or(|since| text(node, "updatedAt").as_str() >= since)
            })
            .collect();
        match variables["order"]["field"].as_str().unwrap() {
            "CREATED_AT" => matching.sort_by_key(|node| node["number"].as_u64()),
            _ => matching.sort_by_key(|node| (text(node, "updatedAt"), node["number"].as_u64())),
        }
        if variables["order"]["direction"] == "DESC" {
            matching.reverse();
        }
        let after = variables["after"].as_str();
        let start: usize = after.map_or(0, |after| after.parse().unwrap());
        let end = matching.len().min(start + size);
        Ok(self.ok(
            "issues",
            json!({
                "totalCount": matching.len(),
                "pageInfo": {"hasNextPage": end < matching.len(), "endCursor": end.to_string()},
                "nodes": matching[start..end],
            }),
        ))
    }

    fn ok(&self, field: &str, value: Value) -> Answer {
        let mut repository = json!({
            "nameWithOwner": self.repo, "hasIssuesEnabled": true, "parent": null
        });
        repository[field] = value;
        Answer {
            output: json!({"data": {"repository": repository}}).to_string(),
            error: String::new(),
            code: Some(0),
        }
    }
}

/// `gh` still prints the data if GitHub reports an error, but ends with 1.
pub fn failed(data: Value, error: Value) -> Answer {
    let message = error["message"].as_str().unwrap_or_default().to_owned();
    Answer {
        output: json!({"data": data, "errors": [error]}).to_string(),
        error: format!("gh: {message}\n"),
        code: Some(1),
    }
}

pub fn too_expensive() -> Answer {
    failed(
        json!({"repository": {"nameWithOwner": REPO, "hasIssuesEnabled": true, "issues": {
            "totalCount": 200, "pageInfo": {"hasNextPage": true, "endCursor": "x"},
            "nodes": [null, null]}}}),
        json!({"type": "RESOURCE_LIMITS_EXCEEDED",
            "message": "Resource limits for this query exceeded."}),
    )
}

/// A ticket in the form GitHub sends it.
pub fn node(ticket: &Ticket) -> Value {
    let (state, reason) = standing(ticket.standing);
    let list = |links: &[Link]| {
        json!({
            "totalCount": links.len(),
            "pageInfo": {"hasNextPage": false, "endCursor": null},
            "nodes": links.iter().map(reference).collect::<Vec<_>>(),
        })
    };
    let ids: Vec<Value> = ticket
        .sub_tickets
        .order
        .iter()
        .map(|id| json!({"id": id}))
        .collect();
    let logins: Vec<Value> = ticket
        .assignees
        .iter()
        .map(|login| json!({"login": login}))
        .collect();
    let labels: Vec<Value> = ticket
        .labels
        .iter()
        .map(|name| json!({"name": name}))
        .collect();
    json!({
        "id": ticket.id, "number": ticket.number, "title": ticket.title, "url": ticket.url,
        "body": ticket.text, "state": state, "stateReason": reason,
        "createdAt": ticket.updated_at, "updatedAt": ticket.updated_at, "closedAt": null,
        "milestone": ticket.milestone.as_ref().map(|title| json!({"title": title})),
        "assignees": {"totalCount": logins.len(), "nodes": logins},
        "labels": {"totalCount": labels.len(), "nodes": labels},
        "parent": ticket.container.as_ref().map(reference),
        "subIssuesSummary": {
            "total": ticket.sub_tickets.total, "completed": ticket.sub_tickets.closed
        },
        "subIssues": {"nodes": ids},
        "issueDependenciesSummary": {"blockedBy": ticket.open_blockers},
        "blockedBy": list(&ticket.blocked_by),
        "blocking": list(&ticket.blocking),
    })
}

fn reference(link: &Link) -> Value {
    let (state, reason) = standing(link.standing);
    let repo = link.name.elsewhere.as_deref().unwrap_or(REPO);
    json!({
        "id": format!("I_{}", link.name.number), "number": link.name.number,
        "title": link.title, "state": state, "stateReason": reason, "url": link.url,
        "repository": {"nameWithOwner": repo},
    })
}

fn standing(standing: Standing) -> (&'static str, Option<&'static str>) {
    match standing {
        Standing::Open => ("OPEN", None),
        Standing::Closed(Reason::Completed) => ("CLOSED", Some("COMPLETED")),
        Standing::Closed(Reason::NotPlanned) => ("CLOSED", Some("NOT_PLANNED")),
        Standing::Closed(Reason::Duplicate) => ("CLOSED", Some("DUPLICATE")),
    }
}
