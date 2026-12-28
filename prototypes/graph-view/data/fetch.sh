#!/bin/sh
# PROTOTYPE: takes a fresh snapshot of all tickets, open and closed. Usage: data/fetch.sh  (needs gh and jq)
cd "$(dirname "$0")" || exit 1
Q='query($owner:String!,$name:String!,$endCursor:String){repository(owner:$owner,name:$name){issues(first:100,after:$endCursor,orderBy:{field:CREATED_AT,direction:ASC}){pageInfo{hasNextPage endCursor} nodes{number title state stateReason body assignees(first:10){nodes{login}} labels(first:20){nodes{name}} milestone{title} parent{number} subIssuesSummary{total completed} blockedBy(first:100){nodes{number}}}}}}'
for r in vennabers mltpy GraphNAMLSS gh-spinne; do
  gh api graphql --paginate --slurp -f query="$Q" -f owner=RMKruse -f name=$r | jq -c '[.[].data.repository.issues.nodes[]
    | {number,title,state,reason:.stateReason,
       assignees:[.assignees.nodes[].login], labels:[.labels.nodes[].name], milestone:.milestone.title,
       parent:.parent.number, subs:.subIssuesSummary, blockedBy:[.blockedBy.nodes[].number],
       textRefs:([(.body//"")|scan("(?<![\\w/])#(\\d+)")[0]|tonumber]|unique),
       body:((.body//"")[0:700])}] | .[]' | jq -s -c '.' | sed 's/},{"number"/},\n{"number"/g' > "$r.json"
done
