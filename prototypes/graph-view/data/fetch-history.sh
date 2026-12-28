#!/bin/sh
# PROTOTYPE: fetches when each ticket was created and each link added or removed. Usage: data/fetch-history.sh  (needs gh and jq)
# One line per event: kind, time in seconds, ticket, other ticket. T created, P Container (sub-ticket link), B blocker, + added, - removed.
cd "$(dirname "$0")/history" || exit 1
Q='query($owner:String!,$name:String!,$endCursor:String){repository(owner:$owner,name:$name){issues(first:50,after:$endCursor,orderBy:{field:CREATED_AT,direction:ASC}){pageInfo{hasNextPage endCursor} nodes{number createdAt timelineItems(first:100,itemTypes:[PARENT_ISSUE_ADDED_EVENT,PARENT_ISSUE_REMOVED_EVENT,BLOCKED_BY_ADDED_EVENT,BLOCKED_BY_REMOVED_EVENT]){nodes{__typename ... on ParentIssueAddedEvent{createdAt parent{number}} ... on ParentIssueRemovedEvent{createdAt parent{number}} ... on BlockedByAddedEvent{createdAt blockingIssue{number}} ... on BlockedByRemovedEvent{createdAt blockingIssue{number}}}}}}}}'
for r in vennabers mltpy GraphNAMLSS; do
  gh api graphql --paginate --slurp -f query="$Q" -f owner=RMKruse -f name=$r | jq -r '.[].data.repository.issues.nodes[] | .number as $n
    | (["T",(.createdAt|fromdateiso8601),$n,0]|@tsv), (.timelineItems.nodes[]
    | [({"ParentIssueAddedEvent":"P+","ParentIssueRemovedEvent":"P-","BlockedByAddedEvent":"B+","BlockedByRemovedEvent":"B-"}[.__typename]),(.createdAt|fromdateiso8601),$n,((.parent//.blockingIssue).number//0)]|@tsv)' | sort -s -n -k2,2 > "$r.tsv"
done
