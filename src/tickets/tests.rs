//! The rules, checked by calculation: tickets in, answers out.

use super::made_up::*;
use super::*;

const OPEN: Standing = Standing::Open;
const DONE: Standing = Standing::Closed(Reason::Completed);

fn numbers(tickets: &[u64]) -> String {
    let names: Vec<String> = tickets.iter().map(|n| format!("#{n}")).collect();
    names.join(" ")
}

/// What closing a ticket frees: at once | later.
fn frees(tickets: &Tickets, number: u64) -> String {
    let frees = tickets.frees(number);
    format!("{} | {}", numbers(&frees.at_once), numbers(&frees.later))
}

/// The lines of all cycles below the start list.
fn cycles(tickets: &Tickets) -> Vec<String> {
    let list = tickets.start_list(&Limit::default());
    list.cycles.iter().map(Hint::to_string).collect()
}

mod states {
    use super::*;

    #[test]
    fn a_ticket_without_anything_in_front_of_it_is_ready() {
        let tickets = repository(vec![open(1)]);
        assert_eq!(tickets.state(1), State::Ready);
    }

    #[test]
    fn a_closed_ticket_is_closed_for_whatever_reason() {
        let tickets = repository(vec![
            closed(1),
            closed_as(2, Reason::NotPlanned),
            closed_as(3, Reason::Duplicate),
        ]);
        assert_eq!(tickets.state(1), State::Closed(Reason::Completed));
        assert_eq!(tickets.state(2), State::Closed(Reason::NotPlanned));
        assert_eq!(tickets.state(3), State::Closed(Reason::Duplicate));
    }

    #[test]
    fn open_sub_tickets_make_a_container_even_if_someone_is_assigned() {
        let tickets = repository(vec![open(1).assigned(), open(2).sub_of(1)]);
        assert_eq!(tickets.state(1), State::Container);
    }

    #[test]
    fn a_container_with_all_sub_tickets_closed_is_a_ticket_like_any_other() {
        let tickets = repository(vec![
            open(1),
            closed(2).sub_of(1),
            closed_as(3, Reason::NotPlanned).sub_of(1),
            open(4).assigned(),
            closed(5).sub_of(4),
            open(6).blocked_by(&[1]),
            closed(7).sub_of(6),
        ]);
        assert_eq!(tickets.state(1), State::Ready);
        assert_eq!(tickets.state(4), State::InProgress);
        assert_eq!(tickets.state(6), State::Blocked);
    }

    #[test]
    fn an_assignee_means_in_progress_even_with_an_open_blocker() {
        let tickets = repository(vec![open(1), open(2).assigned().blocked_by(&[1])]);
        assert_eq!(tickets.state(2), State::InProgress);
    }

    #[test]
    fn only_open_blockers_block() {
        let tickets = repository(vec![
            open(1),
            closed(2),
            open(3).blocked_by(&[1, 2]),
            open(4).blocked_by(&[2]),
        ]);
        assert_eq!(tickets.state(3), State::Blocked);
        assert_eq!(tickets.state(4), State::Ready);
    }

    #[test]
    fn a_blocker_that_only_the_count_knows_still_blocks() {
        let tickets = repository(vec![open(1).unreadable_blockers(1)]);
        assert_eq!(tickets.state(1), State::Blocked);
    }

    #[test]
    fn a_blocker_in_another_repository_blocks_while_it_is_open() {
        let tickets = repository(vec![
            open(1).blocked_elsewhere(elsewhere("other/repo", 5, OPEN)),
            open(2).blocked_elsewhere(elsewhere("other/repo", 6, DONE)),
        ]);
        assert_eq!(tickets.state(1), State::Blocked);
        assert_eq!(tickets.state(2), State::Ready);
    }

    #[test]
    fn a_container_with_an_open_blocker_does_not_block_its_sub_tickets() {
        let tickets = repository(vec![open(1), open(2).blocked_by(&[1]), open(3).sub_of(2)]);
        assert_eq!(tickets.state(3), State::Ready);
    }

    #[test]
    fn sub_tickets_elsewhere_count_through_the_summary() {
        let tickets = repository(vec![
            open(1).subs_elsewhere(1, 2),
            open(2).subs_elsewhere(0, 2),
        ]);
        assert_eq!(tickets.state(1), State::Container);
        assert_eq!(tickets.state(2), State::Ready);
    }

    #[test]
    fn a_ticket_counts_by_its_own_entry_and_not_by_the_copy_in_a_link() {
        let mut sent = as_sent(vec![open(1), open(2).blocked_by(&[1])]);
        sent[0].standing = DONE;
        let mut tickets = Tickets::new(REPO);
        let first = sent.remove(0);
        tickets.take_open(sent);
        tickets.take_all_closed(vec![first], false, "");
        assert_eq!(tickets.state(2), State::Ready);
    }

    #[test]
    fn the_header_counts_ready_in_progress_and_blocked() {
        let tickets = repository(vec![
            open(1),
            open(2).sub_of(1),
            open(3).assigned(),
            open(4).blocked_by(&[2]),
            open(5).blocked_by(&[2]),
            closed(6),
        ]);
        let counts = tickets.counts();
        assert_eq!(
            (counts.ready, counts.in_progress, counts.blocked),
            (1, 1, 2)
        );
    }
}

mod freeing {
    use super::*;

    #[test]
    fn at_once_is_what_waits_for_nothing_else_and_later_is_the_rest_behind_it() {
        let tickets = repository(vec![
            open(1),
            open(2),
            open(3).blocked_by(&[1]),
            open(4).blocked_by(&[1, 2]),
            open(5).blocked_by(&[3]),
        ]);
        assert_eq!(frees(&tickets, 1), "#3 | #4 #5");
        assert_eq!(frees(&tickets, 2), " | #4");
    }

    #[test]
    fn an_assigned_ticket_is_freed_too() {
        let tickets = repository(vec![open(1), open(2).assigned().blocked_by(&[1])]);
        assert_eq!(frees(&tickets, 1), "#2 | ");
    }

    #[test]
    fn the_last_open_sub_ticket_frees_its_container_and_what_that_blocks() {
        let tickets = repository(vec![
            open(1),
            open(2).sub_of(1),
            closed(3).sub_of(1),
            open(4).blocked_by(&[1]),
        ]);
        assert_eq!(frees(&tickets, 2), "#1 | #4");
    }

    #[test]
    fn a_container_that_waits_for_more_is_freed_later() {
        let tickets = repository(vec![open(1).blocked_by(&[5]), open(2).sub_of(1), open(5)]);
        assert_eq!(frees(&tickets, 2), " | #1");
    }

    #[test]
    fn a_container_with_other_open_sub_tickets_is_passed_through_but_not_counted() {
        let tickets = repository(vec![
            open(1),
            open(2).sub_of(1),
            open(3).sub_of(1),
            open(4).blocked_by(&[1]),
            open(5).subs_elsewhere(1, 0),
            open(6).sub_of(5),
        ]);
        assert_eq!(frees(&tickets, 2), " | #4");
        assert_eq!(frees(&tickets, 6), " | ");
    }

    #[test]
    fn tickets_in_a_cycle_or_behind_one_never_count() {
        let tickets = repository(vec![
            open(1),
            open(2).blocked_by(&[1, 4]),
            open(3).blocked_by(&[2]),
            open(4).blocked_by(&[3]),
            open(5).blocked_by(&[4]),
            open(6).blocked_by(&[1]),
        ]);
        assert_eq!(frees(&tickets, 1), "#6 | ");
        assert_eq!(tickets.state(2), State::Blocked);
    }

    #[test]
    fn a_ticket_that_also_waits_for_something_unreadable_or_elsewhere_is_freed_later() {
        let tickets = repository(vec![
            open(1),
            open(2).blocked_by(&[1]).unreadable_blockers(1),
            open(3)
                .blocked_by(&[1])
                .blocked_elsewhere(elsewhere("other/repo", 9, OPEN)),
        ]);
        assert_eq!(frees(&tickets, 1), " | #2 #3");
    }

    #[test]
    fn tickets_in_other_repositories_never_count() {
        let tickets = repository(vec![open(1).blocks_elsewhere(elsewhere(
            "other/repo",
            9,
            OPEN,
        ))]);
        assert_eq!(frees(&tickets, 1), " | ");
    }

    #[test]
    fn what_comes_later_is_sorted_by_step_whatever_the_state_of_the_tickets_in_front() {
        // #9 waits behind a chain of three, one of them In progress; #5 behind two.
        let tickets = repository(vec![
            open(1),
            open(2).assigned(),
            open(3).blocked_by(&[2]),
            open(4).blocked_by(&[3]),
            open(9).blocked_by(&[1, 4]),
            open(10).blocked_by(&[9]),
            open(20).blocked_by(&[1, 3]),
        ]);
        assert_eq!(frees(&tickets, 1), " | #20 #9 #10");
    }

    #[test]
    fn a_blocker_you_cannot_read_or_elsewhere_counts_as_one_step() {
        for unseen in [
            open(9).unreadable_blockers(1),
            open(9).blocked_elsewhere(elsewhere("other/repo", 3, OPEN)),
        ] {
            let tickets = repository(vec![
                open(1),
                open(4).blocked_by(&[1, 9]),
                open(5).blocked_by(&[1, 8]),
                open(8),
                unseen,
            ]);
            assert_eq!(frees(&tickets, 1), " | #5 #4");
        }
    }
}

mod waiting {
    use super::*;

    fn waits(tickets: &Tickets, number: u64) -> String {
        let waits = tickets.waits_for(number);
        let mut names: Vec<String> = waits.on.iter().map(Name::to_string).collect();
        if waits.unreadable > 0 {
            names.push(format!("+{}", waits.unreadable));
        }
        names.join(" ")
    }

    #[test]
    fn a_ticket_names_its_open_blockers_here_and_elsewhere() {
        let tickets = repository(vec![
            open(1),
            closed(2),
            open(3)
                .blocked_by(&[1, 2])
                .blocked_elsewhere(elsewhere("other/repo", 9, OPEN))
                .unreadable_blockers(2),
        ]);
        assert_eq!(waits(&tickets, 3), "#1 other/repo#9 +2");
    }

    #[test]
    fn links_that_follow_from_others_are_not_listed() {
        let tickets = repository(vec![
            open(1),
            open(2).blocked_by(&[1]),
            open(3).blocked_by(&[1, 2]),
        ]);
        assert_eq!(waits(&tickets, 3), "#2");
        assert_eq!(frees(&tickets, 1), "#2 | #3");
    }

    #[test]
    fn a_way_through_a_closed_ticket_hides_no_real_blocker() {
        let tickets = repository(vec![
            open(1),
            closed(2).blocked_by(&[1]),
            open(3).blocked_by(&[1, 2]),
        ]);
        assert_eq!(waits(&tickets, 3), "#1");
    }

    #[test]
    fn a_cycle_in_front_of_a_ticket_does_not_make_its_blockers_vanish() {
        let tickets = repository(vec![
            open(1).blocked_by(&[3]),
            open(2).blocked_by(&[1]),
            open(3).blocked_by(&[2]),
            open(4).blocked_by(&[1, 2, 3]),
        ]);
        assert_eq!(waits(&tickets, 4), "#1 #2 #3");
        assert_eq!(waits(&tickets, 1), "#3");
    }
}

mod text_links {
    use super::*;

    /// Ticket 50 with this text, among the tickets 1 to 20 (even ones closed): its Text links.
    fn text_links(text: &str) -> Vec<u64> {
        let mut made: Vec<MadeUp> = (1..=20)
            .map(|n| if n % 2 == 0 { closed(n) } else { open(n) })
            .collect();
        made.push(open(50).text(text));
        let tickets = repository(made);
        let links = tickets.neighbours(50).unwrap().text_links;
        let mut numbers: Vec<u64> = links.iter().map(|link| link.name.number).collect();
        numbers.sort_unstable();
        numbers
    }

    #[test]
    fn three_forms_count() {
        assert_eq!(text_links("See #1."), [1]);
        assert_eq!(text_links("(#1), #3 and\n#5"), [1, 3, 5]);
        assert_eq!(text_links("See owner/repo#1 and Owner/Repo#3"), [1, 3]);
        assert_eq!(text_links("https://github.com/owner/repo/issues/1"), [1]);
        assert_eq!(
            text_links("[a comment](https://github.com/owner/repo/issues/3#issuecomment-99)"),
            [3]
        );
    }

    #[test]
    fn a_number_glued_to_a_word_or_a_path_does_not_count() {
        assert_eq!(text_links("a#1 7#3 _#5 /#7"), [] as [u64; 0]);
        assert_eq!(text_links("#1a #3_ colour #11ff22"), [] as [u64; 0]);
    }

    #[test]
    fn links_to_other_repositories_do_not_count() {
        assert_eq!(
            text_links("other/repo#1 and other-owner/repo#3"),
            [] as [u64; 0]
        );
        assert_eq!(
            text_links(
                "https://github.com/other/repo/issues/1 https://github.com/owner/repo/pull/3"
            ),
            [] as [u64; 0]
        );
    }

    #[test]
    fn numbers_in_code_do_not_count() {
        assert_eq!(text_links("`#1` and #3"), [3]);
        assert_eq!(text_links("``a ` #1 `` and #3"), [3]);
        assert_eq!(text_links("```\n#1\n```\n#3"), [3]);
        assert_eq!(text_links("~~~text\n#1\n```\n#5\n~~~\n#3"), [3]);
        assert_eq!(text_links("Text\n\n    #1\n\n#3"), [3]);
    }

    #[test]
    fn what_only_looks_like_code_counts() {
        assert_eq!(text_links("a ` and #1"), [1]);
        assert_eq!(text_links("- a\n    - #1\n\n    #3"), [1, 3]);
        assert_eq!(text_links("a `b\n\n#1` c"), [1]);
    }

    #[test]
    fn unknown_tickets_and_the_ticket_itself_are_dropped() {
        assert_eq!(text_links("#50 #999 #2"), [2]);
    }

    #[test]
    fn what_github_already_links_is_dropped() {
        let tickets = repository(vec![
            open(1).text("#2 #3 #4 #5"),
            open(2).sub_of(1).text("#1"),
            open(3).blocked_by(&[1]),
            open(4),
            open(5).text("#1"),
        ]);
        let of = |number| -> Vec<u64> {
            let links = tickets.neighbours(number).unwrap().text_links;
            links.iter().map(|link| link.name.number).collect()
        };
        assert_eq!(of(1), [4, 5]);
        assert_eq!(of(2), [] as [u64; 0]);
        // Both directions count.
        assert_eq!(of(4), [1]);
    }

    /// The blockers that the text of ticket 50 names although GitHub does not know them.
    fn named(text: &str) -> Vec<u64> {
        let mut made: Vec<MadeUp> = (1..=20)
            .map(|n| if n % 2 == 0 { closed(n) } else { open(n) })
            .collect();
        made.push(open(50).text(text));
        let hints = repository(made).hints(50);
        hints
            .iter()
            .filter_map(|hint| match hint {
                Hint::OnlyTextNamesBlocker(number) => Some(*number),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_list_under_a_blocked_by_heading_names_blockers() {
        assert_eq!(
            named("## Blocked by\n\n- #1\n- owner/repo#3\n* #5 and #7\n1. #9"),
            [1, 3, 5, 7, 9]
        );
        assert_eq!(
            named("### blocked by:\n- https://github.com/owner/repo/issues/1"),
            [1]
        );
        assert_eq!(named("## Blocked by\n- #1\n\n## Notes\n- #3"), [1]);
    }

    #[test]
    fn a_line_starting_with_blocked_by_names_blockers() {
        assert_eq!(named("Blocked by #1, #3"), [1, 3]);
        assert_eq!(named("**Blocked by:** #1\nand #3"), [1]);
    }

    #[test]
    fn any_other_way_of_saying_it_names_none() {
        assert_eq!(named("It is blocked by #1"), [] as [u64; 0]);
        assert_eq!(
            named("## Blocked by\n\nNothing, but see #1"),
            [] as [u64; 0]
        );
        assert_eq!(named("## Not blocked by\n- #1"), [] as [u64; 0]);
        assert_eq!(named("Blocked by `#1`"), [] as [u64; 0]);
    }

    #[test]
    fn a_named_blocker_counts_only_while_it_is_open_and_unknown_to_github() {
        assert_eq!(named("Blocked by #2"), [] as [u64; 0]);
        let tickets = repository(vec![
            open(1),
            open(2).blocked_by(&[1]).text("Blocked by #1"),
        ]);
        assert_eq!(tickets.hints(2), []);
    }
}

mod hints {
    use super::*;

    fn sentences(tickets: &Tickets, number: u64) -> Vec<String> {
        tickets.hints(number).iter().map(Hint::to_string).collect()
    }

    #[test]
    fn a_container_with_all_sub_tickets_closed() {
        let tickets = repository(vec![
            open(1).subs_elsewhere(0, 1),
            closed(2).sub_of(1),
            closed_as(3, Reason::NotPlanned).sub_of(1),
        ]);
        assert_eq!(sentences(&tickets, 1), ["all 3 sub-tickets closed"]);
        let single = repository(vec![open(1), closed(2).sub_of(1)]);
        assert_eq!(sentences(&single, 1), ["its only sub-ticket is closed"]);
    }

    #[test]
    fn a_text_that_names_a_blocker_github_does_not_know() {
        let tickets = repository(vec![open(12), open(13).text("Blocked by #12")]);
        assert_eq!(
            sentences(&tickets, 13),
            ["the text names #12 as a blocker, GitHub does not"]
        );
        assert_eq!(tickets.state(13), State::Ready);
    }

    #[test]
    fn blockers_you_cannot_read() {
        let tickets = repository(vec![
            open(1).unreadable_blockers(1),
            open(2).unreadable_blockers(2),
        ]);
        assert_eq!(sentences(&tickets, 1), ["1 blocker you cannot see"]);
        assert_eq!(sentences(&tickets, 2), ["2 blockers you cannot see"]);
    }

    #[test]
    fn assigned_but_with_an_open_blocker() {
        let tickets = repository(vec![
            open(11),
            open(12),
            open(13).assigned().blocked_by(&[11, 12]),
            open(14).blocked_by(&[12]),
        ]);
        assert_eq!(sentences(&tickets, 13), ["waits for #11 #12"]);
        // For a Blocked ticket this is no contradiction.
        assert_eq!(sentences(&tickets, 14), [] as [&str; 0]);
    }

    #[test]
    fn a_container_that_waits_while_its_sub_ticket_does_not() {
        let tickets = repository(vec![
            open(12),
            open(1).blocked_by(&[12]),
            open(2).sub_of(1),
            open(3).blocked_by(&[12]),
            open(4).sub_of(3).blocked_by(&[12]),
        ]);
        assert_eq!(sentences(&tickets, 1), ["waits for #12"]);
        assert_eq!(sentences(&tickets, 3), [] as [&str; 0]);
    }

    #[test]
    fn a_blocker_closed_as_not_planned_or_duplicate_has_no_mark() {
        let tickets = repository(vec![
            closed_as(12, Reason::NotPlanned),
            closed_as(13, Reason::Duplicate),
            closed(14),
            open(15).blocked_by(&[12, 13, 14]),
        ]);
        assert_eq!(
            sentences(&tickets, 15),
            [
                "#12 was closed as not planned",
                "#13 was closed as a duplicate"
            ]
        );
        assert!(tickets.hints(15).iter().all(|hint| !hint.has_mark()));
    }

    #[test]
    fn a_container_waits_although_one_sub_ticket_waits_for_the_same() {
        let tickets = repository(vec![
            open(1),
            open(10).blocked_by(&[1]),
            open(11).sub_of(10).blocked_by(&[1]),
            open(12).sub_of(10),
        ]);
        assert_eq!(sentences(&tickets, 10), ["waits for #1"]);
    }

    #[test]
    fn a_blocker_closed_as_not_planned_needs_no_entry_of_its_own() {
        let not_planned = Standing::Closed(Reason::NotPlanned);
        let tickets = repository(vec![open(1).blocked_elsewhere(elsewhere(
            "other/repo",
            5,
            not_planned,
        ))]);
        let sentence = "other/repo#5 was closed as not planned";
        assert_eq!(sentences(&tickets, 1), [sentence]);
    }

    #[test]
    fn a_cycle_names_all_its_tickets() {
        let tickets = repository(vec![
            open(1).blocked_by(&[3]),
            open(2).blocked_by(&[1]),
            open(3).blocked_by(&[2]),
        ]);
        let cycle = "Cycle: #1 #2 #3 wait for each other";
        assert_eq!(sentences(&tickets, 2), [cycle]);
        assert_eq!(cycles(&tickets), [cycle]);
    }

    #[test]
    fn a_ring_of_exactly_a_container_and_its_sub_ticket_has_its_own_sentence() {
        let tickets = repository(vec![open(6), open(7).sub_of(6).blocked_by(&[6])]);
        let cycle = "Cycle: #7 waits for #6, its own Container";
        assert_eq!(sentences(&tickets, 6), [cycle]);
        assert_eq!(sentences(&tickets, 7), [cycle]);
    }

    #[test]
    fn rings_that_share_a_ticket_are_one_cycle_with_the_general_sentence() {
        let tickets = repository(vec![
            open(6),
            open(7).sub_of(6).blocked_by(&[6]),
            open(8).sub_of(6).blocked_by(&[6]),
        ]);
        assert_eq!(cycles(&tickets), ["Cycle: #6 #7 #8 wait for each other"]);
    }

    #[test]
    fn closed_tickets_get_no_hint_and_make_no_cycle() {
        let tickets = repository(vec![
            open(1),
            closed(2).blocked_by(&[1]),
            closed(3).blocked_by(&[5]),
            closed(4).blocked_by(&[3]),
            closed(5).blocked_by(&[4]),
        ]);
        assert_eq!(sentences(&tickets, 2), [] as [&str; 0]);
        assert_eq!(cycles(&tickets), [] as [&str; 0]);
    }
}

/// The start list as text: one line per heading or row.
fn list(tickets: &Tickets, limit: &Limit) -> Vec<String> {
    let mut lines = vec![];
    for group in tickets.start_list(limit).groups {
        lines.push(match group.container {
            Some(heading) => format!("[{}]", heading.name),
            None => "[]".into(),
        });
        for row in group.rows {
            let new = if row.is_new { " new" } else { "" };
            lines.push(format!(
                "#{} {}/{}{new}",
                row.number, row.frees.at_once, row.frees.later
            ));
        }
    }
    lines
}

fn everything() -> Limit {
    Limit::default()
}

mod order {
    use super::*;

    #[test]
    fn the_ticket_that_frees_the_most_in_total_comes_first_then_the_lowest_number() {
        let tickets = repository(vec![
            open(1),
            open(2),
            open(3),
            open(4),
            open(5).blocked_by(&[3]),
            open(6).blocked_by(&[4]),
            open(7).blocked_by(&[6]),
        ]);
        assert_eq!(
            list(&tickets, &everything()),
            ["[]", "#4 1/1", "#3 1/0", "#1 0/0", "#2 0/0"]
        );
    }

    #[test]
    fn a_tie_goes_by_the_order_of_the_sub_tickets_on_github() {
        let tickets = repository(vec![
            open(1),
            open(4).sub_of(1),
            open(2).sub_of(1),
            open(3).sub_of(1),
        ]);
        assert_eq!(
            list(&tickets, &everything()),
            ["[#1]", "#4 0/0", "#2 0/0", "#3 0/0"]
        );
    }

    #[test]
    fn in_progress_comes_after_ready_in_the_same_container() {
        let tickets = repository(vec![
            open(1),
            open(2).sub_of(1).assigned(),
            open(3).sub_of(1),
            open(4).sub_of(1).blocked_by(&[2]),
        ]);
        assert_eq!(list(&tickets, &everything()), ["[#1]", "#3 0/0", "#2 1/0"]);
    }

    #[test]
    fn the_group_with_the_best_ready_ticket_comes_first() {
        let tickets = repository(vec![
            open(1),
            open(2).sub_of(1),
            open(3),
            open(4).sub_of(3),
            open(5).blocked_by(&[4]),
            open(6),
            // Frees the most, but is In progress, so its group comes last.
            open(7),
            open(8).sub_of(7).assigned(),
            open(9).blocked_by(&[8]),
            open(10).blocked_by(&[8]),
        ]);
        assert_eq!(
            list(&tickets, &everything()),
            [
                "[#3]", "#4 2/0", "[#1]", "#2 1/0", "[]", "#6 0/0", "[#7]", "#8 3/0"
            ]
        );
    }

    #[test]
    fn groups_that_tie_go_by_the_lowest_container_and_no_container_stands_last() {
        let tickets = repository(vec![
            open(1),
            open(8),
            open(9),
            open(2).sub_of(9),
            open(3).sub_of(9),
            open(4).sub_of(8),
            open(5).sub_of(8),
        ]);
        let lines = list(&tickets, &everything());
        let headings: Vec<&String> = lines.iter().filter(|l| l.starts_with('[')).collect();
        assert_eq!(headings, ["[#8]", "[#9]", "[]"]);
    }

    #[test]
    fn a_ticket_whose_container_is_closed_has_none() {
        let tickets = repository(vec![
            closed(1),
            open(3).sub_of(1),
            open(2).sub_of(1),
            open(4),
        ]);
        assert_eq!(
            list(&tickets, &everything()),
            ["[]", "#2 0/0", "#3 0/0", "#4 0/0"]
        );
    }

    #[test]
    fn a_container_inside_another_has_its_own_heading() {
        let tickets = repository(vec![
            open(1),
            open(2).sub_of(1),
            open(3).sub_of(2),
            open(4).sub_of(1),
        ]);
        // Closing #3 closes #2, but #1 has another open sub-ticket.
        assert_eq!(
            list(&tickets, &everything()),
            ["[#2]", "#3 1/0", "[#1]", "#4 0/0"]
        );
    }

    #[test]
    fn a_container_in_another_repository_is_a_heading_too() {
        let tickets = repository(vec![
            open(1).sub_of_elsewhere(elsewhere("other/repo", 7, OPEN)),
            open(2),
        ]);
        assert_eq!(
            list(&tickets, &everything()),
            ["[other/repo#7]", "#1 0/0", "[]", "#2 0/0"]
        );
    }

    #[test]
    fn a_container_with_all_sub_tickets_closed_has_a_row_of_its_own() {
        let tickets = repository(vec![open(1), closed(2).sub_of(1), open(3).blocked_by(&[1])]);
        assert_eq!(list(&tickets, &everything()), ["[]", "#1 1/0"]);
    }

    #[test]
    fn the_end_of_the_list_counts_blocked_tickets_and_names_cycles() {
        let tickets = repository(vec![
            open(1).blocked_by(&[3]),
            open(2).blocked_by(&[1]),
            open(3).blocked_by(&[2]),
            open(4).blocked_by(&[3]),
        ]);
        let list = tickets.start_list(&everything());
        assert_eq!(list.groups, []);
        assert_eq!(list.blocked, 4);
        assert_eq!(
            list.cycles[0].to_string(),
            "Cycle: #1 #2 #3 wait for each other"
        );
    }
}

mod rows {
    use super::*;

    fn row(tickets: &Tickets, number: u64) -> Row {
        let list = tickets.start_list(&everything());
        let mut rows = list.groups.into_iter().flat_map(|group| group.rows);
        rows.find(|row| row.number == number).expect("a row")
    }

    #[test]
    fn a_row_names_the_lowest_open_text_link_and_counts_the_others() {
        let tickets = repository(vec![
            closed(1),
            open(12),
            open(14),
            open(15),
            open(20).text("#15 #14 #12 #1"),
            open(21).text("#1"),
        ]);
        let text_link = row(&tickets, 20).text_link.unwrap();
        assert_eq!(
            (text_link.number, text_link.names_blocker, text_link.others),
            (12, false, 2)
        );
        assert_eq!(row(&tickets, 21).text_link, None);
        // Only links from the ticket's own text.
        assert_eq!(row(&tickets, 12).text_link, None);
    }

    #[test]
    fn a_text_that_names_an_unknown_blocker_comes_before_any_other_text_link() {
        let tickets = repository(vec![
            open(12),
            open(14),
            open(20).text("#12\nBlocked by #14"),
        ]);
        let text_link = row(&tickets, 20).text_link.unwrap();
        assert_eq!(
            (text_link.number, text_link.names_blocker, text_link.others),
            (14, true, 1)
        );
    }

    #[test]
    fn any_other_hint_is_one_mark() {
        let tickets = repository(vec![
            open(1),
            open(2).assigned().blocked_by(&[1]),
            open(3).text("Blocked by #1"),
            closed_as(4, Reason::NotPlanned),
            open(5).blocked_by(&[4]),
        ]);
        assert!(row(&tickets, 2).has_hint);
        assert!(!row(&tickets, 3).has_hint);
        assert!(!row(&tickets, 5).has_hint);
    }

    #[test]
    fn a_heading_carries_the_hints_of_its_container() {
        let tickets = repository(vec![open(12), open(1).blocked_by(&[12]), open(2).sub_of(1)]);
        let list = tickets.start_list(&everything());
        let heading = list
            .groups
            .iter()
            .find_map(|group| group.container.as_ref());
        assert_eq!(heading.unwrap().hints[0].to_string(), "waits for #12");
    }
}

mod pretending {
    use super::*;

    #[test]
    fn a_pretended_ticket_counts_as_closed_and_what_became_ready_is_new() {
        let mut tickets = repository(vec![open(1), open(2).blocked_by(&[1]), open(3)]);
        tickets.pretend(1);
        assert_eq!(tickets.state(1), State::PretendedClosed);
        assert_eq!(tickets.state(2), State::Ready);
        assert_eq!(
            list(&tickets, &everything()),
            ["[]", "#2 0/0 new", "#3 0/0"]
        );
        assert_eq!(tickets.counts().blocked, 0);
    }

    #[test]
    fn undoing_takes_back_the_last_one() {
        let mut tickets = repository(vec![open(1), open(2).blocked_by(&[1]), open(3)]);
        tickets.pretend(1);
        tickets.pretend(2);
        assert_eq!(tickets.pretended(), [1, 2]);
        assert_eq!(tickets.undo(), Some(2));
        assert_eq!(tickets.state(2), State::Ready);
        assert_eq!(tickets.undo(), Some(1));
        assert_eq!(tickets.state(2), State::Blocked);
        assert_eq!(tickets.undo(), None);
    }

    #[test]
    fn closing_the_last_sub_ticket_makes_the_container_ready() {
        let mut tickets = repository(vec![open(1), open(2).sub_of(1)]);
        tickets.pretend(2);
        assert_eq!(list(&tickets, &everything()), ["[]", "#1 0/0 new"]);
    }

    #[test]
    fn a_pretended_blocker_does_not_look_unreadable() {
        let mut tickets = repository(vec![open(1), open(2).blocked_by(&[1])]);
        tickets.pretend(1);
        assert_eq!(tickets.hints(2), []);
        assert_eq!(tickets.state(2), State::Ready);
    }

    #[test]
    fn a_pretence_survives_a_refresh_but_ends_when_the_ticket_is_really_closed() {
        let sent = as_sent(vec![open(1), open(2).blocked_by(&[1])]);
        let mut tickets = Tickets::new(REPO);
        tickets.take_open(sent.clone());
        tickets.pretend(1);
        tickets.take_refresh(sent.clone(), vec![]);
        assert_eq!(tickets.pretended(), [1]);
        let done = as_sent(vec![closed(1), open(2).blocked_by(&[1])]);
        tickets.take_refresh(vec![done[1].clone()], vec![done[0].clone()]);
        assert_eq!(tickets.pretended(), [] as [u64; 0]);
        assert_eq!(tickets.state(1), State::Closed(Reason::Completed));
    }
}

mod limiting {
    use super::*;

    fn limit(labels: &[&str], milestone: Option<&str>) -> Limit {
        Limit {
            labels: labels.iter().map(|label| label.to_string()).collect(),
            milestone: milestone.map(String::from),
        }
    }

    fn some() -> Tickets {
        repository(vec![
            open(1).labels(&["bug"]).milestone("v1"),
            open(2).labels(&["bug", "help"]).milestone("v2"),
            open(3).labels(&["help"]),
            open(4).labels(&["bug"]).milestone("v1").blocked_by(&[3]),
            open(5).blocked_by(&[4]),
        ])
    }

    #[test]
    fn a_ticket_must_have_every_label_and_the_milestone_itself() {
        let tickets = some();
        assert_eq!(
            list(&tickets, &limit(&["bug"], None)),
            ["[]", "#1 0/0", "#2 0/0"]
        );
        assert_eq!(
            list(&tickets, &limit(&["bug", "help"], None)),
            ["[]", "#2 0/0"]
        );
        assert_eq!(
            list(&tickets, &limit(&["bug"], Some("v1"))),
            ["[]", "#1 0/0"]
        );
        let in_container = repository(vec![open(1).labels(&["bug"]), open(2).sub_of(1)]);
        assert_eq!(list(&in_container, &limit(&["bug"], None)), [] as [&str; 0]);
    }

    #[test]
    fn what_a_ticket_frees_stays_complete() {
        assert_eq!(
            list(&some(), &limit(&["help"], None)),
            ["[]", "#3 1/1", "#2 0/0"]
        );
    }

    #[test]
    fn only_visible_tickets_decide_the_order_of_the_groups() {
        let tickets = repository(vec![
            open(1),
            open(2).sub_of(1).labels(&["bug"]),
            open(3).sub_of(1),
            open(4),
            open(5).sub_of(4),
            open(6).sub_of(4).labels(&["bug"]),
            open(7).blocked_by(&[5]),
        ]);
        let headings = |limit: &Limit| -> Vec<String> {
            let list = list(&tickets, limit);
            list.into_iter()
                .filter(|line| line.starts_with('['))
                .collect()
        };
        assert_eq!(headings(&everything()), ["[#4]", "[#1]"]);
        assert_eq!(headings(&limit(&["bug"], None)), ["[#1]", "[#4]"]);
    }

    #[test]
    fn the_end_of_the_list_counts_only_matching_tickets_but_the_header_all() {
        let tickets = some();
        let list = tickets.start_list(&limit(&["bug"], None));
        assert_eq!((list.shown(), list.of, list.blocked), (2, 3, 1));
        assert_eq!(tickets.counts().blocked, 2);
    }

    #[test]
    fn a_cycle_appears_if_one_of_its_tickets_matches_and_is_named_whole() {
        let tickets = repository(vec![
            open(1).blocked_by(&[3]).labels(&["bug"]),
            open(2).blocked_by(&[1]),
            open(3).blocked_by(&[2]),
        ]);
        let cycles = tickets.start_list(&limit(&["bug"], None)).cycles;
        assert_eq!(cycles[0].to_string(), "Cycle: #1 #2 #3 wait for each other");
        assert_eq!(tickets.start_list(&limit(&["other"], None)).cycles, []);
    }

    #[test]
    fn a_pretence_can_free_tickets_outside() {
        let mut tickets = some();
        tickets.pretend(3);
        assert_eq!(tickets.start_list(&limit(&["help"], None)).new_outside, 1);
        assert_eq!(tickets.start_list(&limit(&["bug"], None)).new_outside, 0);
    }

    #[test]
    fn each_value_says_how_many_rows_it_would_leave_within_the_limit() {
        let values = |limit: &Limit| -> Vec<String> {
            let values = some().limit_values(limit);
            values
                .iter()
                .map(|value| {
                    let chosen = if value.is_chosen { "*" } else { "" };
                    format!("{}{chosen} {}", value.name, value.rows)
                })
                .collect()
        };
        assert_eq!(values(&everything()), ["v1 1", "v2 1", "bug 2", "help 2"]);
        // Another milestone would replace the chosen one.
        assert_eq!(
            values(&limit(&["help"], Some("v1"))),
            ["v1* 0", "v2 1", "bug 0", "help* 0"]
        );
        // A chosen value whose label is gone can still be switched off.
        assert_eq!(
            values(&limit(&["gone"], None)),
            ["v1 0", "v2 0", "bug 0", "gone* 0", "help 0"]
        );
    }
}

mod neighbours {
    use super::*;

    fn names(neighbours: &[Neighbour]) -> String {
        let names: Vec<String> = neighbours
            .iter()
            .map(|n| match n.beyond {
                0 => n.name.to_string(),
                beyond => format!("{}+{beyond}", n.name),
            })
            .collect();
        names.join(" ")
    }

    #[test]
    fn each_kind_of_link_has_its_side() {
        let tickets = repository(vec![
            open(1),
            open(2),
            open(3).sub_of(1).blocked_by(&[2]).text("see #9"),
            open(4).blocked_by(&[3]),
            open(5).blocked_by(&[4]),
            open(6).sub_of(3),
            open(7).sub_of(6),
            open(9),
        ]);
        let around = tickets.neighbours(3).unwrap();
        assert_eq!(around.container.as_ref().unwrap().name, Name::here(1));
        assert_eq!(names(&around.blockers.shown), "#2");
        assert_eq!(names(&around.freed.shown), "#4+1");
        assert_eq!(names(&around.sub_tickets), "#6+1");
        assert_eq!(names(&around.text_links), "#9");
    }

    #[test]
    fn links_that_follow_from_others_are_only_counted() {
        let tickets = repository(vec![
            open(1),
            open(2).blocked_by(&[1]),
            open(3).blocked_by(&[1, 2]),
        ]);
        let blockers = tickets.neighbours(3).unwrap().blockers;
        assert_eq!(
            (names(&blockers.shown).as_str(), blockers.implied),
            ("#2+1", 1)
        );
        let freed = tickets.neighbours(1).unwrap().freed;
        assert_eq!((names(&freed.shown).as_str(), freed.implied), ("#2+1", 1));
    }

    #[test]
    fn one_of_several_sub_tickets_hides_no_blocker_of_its_container() {
        let several = vec![
            open(1),
            open(10).blocked_by(&[1]),
            open(11).sub_of(10).blocked_by(&[1]),
            open(12).sub_of(10),
        ];
        let blockers = repository(several).neighbours(10).unwrap().blockers;
        assert_eq!(
            (names(&blockers.shown).as_str(), blockers.implied),
            ("#1", 0)
        );
        // The last open one frees its Container.
        let last = vec![
            open(1),
            open(10).blocked_by(&[1]),
            open(11).sub_of(10).blocked_by(&[1]),
            closed(12).sub_of(10),
        ];
        let blockers = repository(last).neighbours(10).unwrap().blockers;
        assert_eq!((names(&blockers.shown).as_str(), blockers.implied), ("", 1));
    }

    #[test]
    fn tickets_that_wait_but_are_not_freed_are_told_apart() {
        let tickets = repository(vec![
            open(1).blocks_elsewhere(elsewhere("other/tool", 8, OPEN)),
            open(2).blocked_by(&[1]),
            open(3).blocked_by(&[1]),
            open(4).sub_of(3),
            open(5).blocked_by(&[7]),
            open(6).blocked_by(&[5]),
            open(7).blocked_by(&[6]),
        ]);
        let freed = |number| tickets.neighbours(number).unwrap().freed;
        // Not the Container with another open sub-ticket, nor the ticket elsewhere.
        assert_eq!((freed(1).shown.len(), freed(1).freed), (3, 1));
        assert_eq!((freed(5).shown.len(), freed(5).freed), (1, 0), "a cycle");
    }

    #[test]
    fn everything_beyond_a_neighbour_counts() {
        let tickets = repository(vec![
            open(1).blocked_by(&[2]),
            open(2)
                .blocked_elsewhere(elsewhere("other/repo", 5, OPEN))
                .unreadable_blockers(1),
            open(3)
                .blocks_elsewhere(elsewhere("other/repo", 6, OPEN))
                .blocked_by(&[1]),
            open(20),
            open(21).sub_of(20),
            open(22).sub_of(21),
            open(23).sub_of(22).subs_elsewhere(2, 0),
        ]);
        let around = tickets.neighbours(1).unwrap();
        assert_eq!(names(&around.blockers.shown), "#2+2");
        assert_eq!(names(&around.freed.shown), "#3+1");
        let around = tickets.neighbours(22).unwrap();
        assert_eq!(names(around.container.as_slice()), "#21+1");
        assert_eq!(names(&around.sub_tickets), "#23+2");
    }

    #[test]
    fn a_container_elsewhere_has_the_state_its_link_carries() {
        let state = |standing| {
            let one = open(1).sub_of_elsewhere(elsewhere("other/repo", 5, standing));
            repository(vec![one])
                .neighbours(1)
                .unwrap()
                .container
                .unwrap()
                .state
        };
        let not_planned = Standing::Closed(Reason::NotPlanned);
        assert_eq!(state(not_planned), State::Closed(Reason::NotPlanned));
        assert_eq!(state(OPEN), State::Container, "this one is open");
    }

    #[test]
    fn a_link_with_a_closed_end_may_follow_through_closed_tickets() {
        let tickets = repository(vec![
            closed(1),
            closed(2).blocked_by(&[1]),
            open(3).blocked_by(&[1, 2]),
        ]);
        assert_eq!(
            names(&tickets.neighbours(3).unwrap().blockers.shown),
            "#2+1"
        );
    }

    #[test]
    fn closed_and_pretended_tickets_stand_below_the_open_ones() {
        let mut tickets = repository(vec![
            closed(1),
            open(2),
            open(3).assigned(),
            open(4),
            open(5).blocked_by(&[1, 2, 3, 4]),
        ]);
        tickets.pretend(2);
        assert_eq!(
            names(&tickets.neighbours(5).unwrap().blockers.shown),
            "#4 #3 #1 #2"
        );
    }

    #[test]
    fn sub_tickets_keep_their_order_on_github() {
        let tickets = repository(vec![
            open(1),
            closed(5).sub_of(1),
            open(4).sub_of(1),
            open(2).sub_of(1),
        ]);
        assert_eq!(
            names(&tickets.neighbours(1).unwrap().sub_tickets),
            "#4 #2 #5"
        );
    }

    #[test]
    fn tickets_elsewhere_appear_with_what_the_link_carries() {
        let tickets = repository(vec![
            open(1)
                .blocked_elsewhere(elsewhere("other/repo", 7, OPEN))
                .blocks_elsewhere(elsewhere("other/repo", 8, DONE)),
        ]);
        let around = tickets.neighbours(1).unwrap();
        let blocker = &around.blockers.shown[0];
        assert_eq!(blocker.name.to_string(), "other/repo#7");
        assert_eq!(blocker.title, "Ticket 7 of other/repo");
        assert_eq!(blocker.state, State::Unknown);
        assert_eq!(
            around.freed.shown[0].state,
            State::Closed(Reason::Completed)
        );
    }

    #[test]
    fn a_closed_ticket_that_is_not_loaded_appears_through_its_link() {
        let sent = as_sent(vec![closed(1), open(2).blocked_by(&[1])]);
        let mut tickets = Tickets::new(REPO);
        tickets.take_open(vec![sent[1].clone()]);
        let blocker = &tickets.neighbours(2).unwrap().blockers.shown[0];
        assert_eq!(blocker.name, Name::here(1));
        assert_eq!(blocker.state, State::Closed(Reason::Completed));
    }

    #[test]
    fn sub_tickets_elsewhere_are_only_a_count() {
        let tickets = repository(vec![open(1).subs_elsewhere(1, 1), open(2).sub_of(1)]);
        let around = tickets.neighbours(1).unwrap();
        assert_eq!(
            (around.sub_tickets.len(), around.unseen_sub_tickets),
            (1, 2)
        );
    }
}

mod searching {
    use super::*;

    fn some() -> Tickets {
        repository(vec![
            closed(3).title("Write the README"),
            open(12).title("Write the reader"),
            open(30).title("Compare 12 readers"),
            open(112).title("Something else"),
            closed(120).title("Old"),
        ])
    }

    #[test]
    fn every_word_must_occur_in_the_number_or_the_title() {
        assert_eq!(some().search("write READ"), [12, 3]);
        assert_eq!(some().search("readers 30"), [30]);
        assert_eq!(some().search("write nothing"), [] as [u64; 0]);
    }

    #[test]
    fn the_exact_number_comes_first_then_open_then_closed_tickets() {
        assert_eq!(some().search("12"), [12, 30, 112, 120]);
        assert_eq!(some().search("#12"), [12, 30, 112, 120]);
        assert_eq!(some().search("3"), [3, 30]);
    }

    #[test]
    fn nothing_typed_finds_everything() {
        assert_eq!(some().search(" "), [12, 30, 112, 3, 120]);
    }
}

mod merging {
    use super::*;

    fn known(tickets: &Tickets) -> Vec<u64> {
        tickets.all().iter().map(|ticket| ticket.number).collect()
    }

    #[test]
    fn a_ticket_that_was_open_and_is_in_neither_result_is_gone() {
        let mut tickets = repository(vec![open(1), open(2), closed(3)]);
        tickets.take_refresh(as_sent(vec![open(2)]), vec![]);
        assert_eq!(known(&tickets), [2, 3]);
    }

    #[test]
    fn if_a_ticket_arrives_twice_the_newer_one_counts() {
        let mut tickets = Tickets::new(REPO);
        let older = as_sent(vec![open(1).updated("2026-12-01T10:00:00Z")]);
        let newer = as_sent(vec![closed(1).updated("2026-12-01T11:00:00Z")]);
        tickets.take_refresh(older.clone(), newer.clone());
        assert_eq!(tickets.state(1), State::Closed(Reason::Completed));
        tickets.take_one(older[0].clone());
        assert_eq!(tickets.state(1), State::Closed(Reason::Completed));
    }

    #[test]
    fn a_full_load_drops_closed_tickets_that_are_gone() {
        let mut tickets = repository(vec![
            open(1),
            closed(2),
            closed(3).updated("2026-12-24T00:00:00Z"),
        ]);
        // #3 was closed while the full load was running, so the load cannot know it.
        tickets.take_all_closed(as_sent(vec![closed(4)]), false, "2026-12-20T00:00:00Z");
        assert_eq!(known(&tickets), [1, 3, 4]);
    }

    #[test]
    fn a_full_load_that_leaves_out_older_tickets_drops_none_of_them() {
        let mut tickets = repository(vec![closed(2).updated("2020-01-01T00:00:00Z"), closed(3)]);
        let loaded = as_sent(vec![closed(4).updated("2026-01-01T00:00:00Z")]);
        tickets.take_all_closed(loaded, true, "2026-12-20T00:00:00Z");
        assert_eq!(known(&tickets), [2, 4]);
        assert_eq!(tickets.closed(), ClosedTickets::OlderLeftOut);
    }

    #[test]
    fn where_one_end_of_a_link_is_open_its_list_counts() {
        // The closed ticket still says it blocks #2, the open one knows better.
        let mut sent = as_sent(vec![closed(1), open(2).blocked_by(&[1])]);
        sent[1].blocked_by.clear();
        let mut tickets = Tickets::new(REPO);
        tickets.take_refresh(vec![sent.remove(1)], sent);
        assert_eq!(tickets.neighbours(2).unwrap().blockers.shown, []);
        assert_eq!(tickets.neighbours(1).unwrap().freed.shown, []);
    }
}
