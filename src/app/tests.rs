//! Keys and news in, a drawn window out.

use super::*;
use crate::loading::github::Open;
use crate::tickets::made_up::{MadeUp, as_sent, closed, closed_as, elsewhere, open};
use crate::tickets::{ClosedTickets, Reason, Standing, Ticket};
use jiff::Timestamp;
use jiff::tz::{TimeZone, offset};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::style::{Color, Modifier};

const REPO: &str = "owner/repo";

/// 2026-12-26, 14:05 in a zone one hour ahead.
const NOW: i64 = 1_798_290_300;

fn now() -> ZonedDateTime {
    let zone = TimeZone::fixed(offset(1));
    Timestamp::from_second(NOW).unwrap().to_zoned_datetime(zone)
}

fn times_at(refreshed_at: i64) -> Times {
    Times {
        refreshed_at: Some(refreshed_at),
        full_at: Some(refreshed_at),
        seen: Some(String::new()),
    }
}

/// A window of the tool with everything around it made up.
struct Window {
    app: App,
    terminal: Terminal<TestBackend>,
    /// What was drawn last. The backend itself keeps old signs behind wide ones, which a real
    /// terminal clears.
    drawn: Buffer,
    wishes: Vec<Wish>,
}

impl Window {
    /// Nothing is loaded yet.
    fn empty(columns: u16, rows: u16, look: Look) -> Self {
        let mut window = Window {
            app: App::new(REPO, None, look),
            terminal: Terminal::new(TestBackend::new(columns, rows)).unwrap(),
            drawn: Buffer::default(),
            wishes: vec![],
        };
        window.draw();
        window
    }

    fn with(tickets: Vec<Ticket>, columns: u16, rows: u16) -> Self {
        Self::looking(tickets, columns, rows, Look::new(false))
    }

    fn looking(tickets: Vec<Ticket>, columns: u16, rows: u16, look: Look) -> Self {
        let mut window = Self::empty(columns, rows, look);
        let (open, closed) = split(tickets);
        window.open(open);
        window.closed(closed, false);
        window
    }

    fn open(&mut self, tickets: Vec<Ticket>) {
        let open = Open {
            tickets,
            repo: REPO.into(),
        };
        self.news(News::Open {
            open,
            times: times_at(NOW),
        });
    }

    fn closed(&mut self, tickets: Vec<Ticket>, older_left_out: bool) {
        let closed = AllClosed {
            tickets,
            older_left_out,
            seen: "2026-12-30".into(),
        };
        self.news(News::AllClosed {
            closed,
            times: times_at(NOW),
        });
    }

    fn refresh(&mut self, tickets: Vec<Ticket>) {
        let (tickets, changed) = split(tickets);
        let open = Open {
            tickets,
            repo: REPO.into(),
        };
        self.news(News::Refreshed {
            open,
            changed,
            times: times_at(NOW),
        });
    }

    fn news(&mut self, news: News) {
        let wish = self.app.news(news);
        self.wishes.extend(wish);
        self.draw();
    }

    /// Presses one key after the other. `<Name>` stands for a key without a letter.
    fn press(&mut self, keys: &str) -> &mut Self {
        let mut rest = keys;
        while let Some(letter) = rest.chars().next() {
            let end = rest.find('>').filter(|&end| letter == '<' && end > 1);
            let (code, length) = match end {
                Some(end) => (named(&rest[1..end]), end + 1),
                None => (KeyCode::Char(letter), letter.len_utf8()),
            };
            self.press_one(KeyEvent::new(code, KeyModifiers::NONE));
            rest = &rest[length..];
        }
        self
    }

    fn press_one(&mut self, event: KeyEvent) {
        let wish = self.app.key(event);
        self.wishes.extend(wish);
        self.draw();
    }

    fn resize(&mut self, columns: u16, rows: u16) {
        self.terminal.backend_mut().resize(columns, rows);
        self.terminal.autoresize().unwrap();
        self.draw();
    }

    fn draw(&mut self) {
        let frame = self
            .terminal
            .draw(|frame| self.app.draw(frame, &now()))
            .unwrap();
        self.drawn = frame.buffer.clone();
    }

    fn lines(&self) -> Vec<String> {
        let buffer = &self.drawn;
        let row = |y| -> String {
            let mut line = String::new();
            let mut covered = 0;
            for x in 0..buffer.area.width {
                // A wide sign covers the cell behind it.
                if covered > 0 {
                    covered -= 1;
                    continue;
                }
                let symbol = buffer[(x, y)].symbol();
                covered = look::width(symbol).saturating_sub(1);
                line.push_str(symbol);
            }
            line.trim_end().to_owned()
        };
        (0..buffer.area.height).map(row).collect()
    }

    fn text(&self) -> String {
        self.lines().join("\n")
    }

    fn bottom(&self) -> String {
        self.lines().pop().unwrap()
    }

    /// The rows that are shown reversed.
    fn chosen_rows(&self) -> Vec<u16> {
        let buffer = &self.drawn;
        let is_reversed = |x, y| buffer[(x, y)].modifier.contains(Modifier::REVERSED);
        (0..buffer.area.height)
            .filter(|&y| (0..buffer.area.width).any(|x| is_reversed(x, y)))
            .collect()
    }

    /// What stands in the reversed part.
    fn chosen(&self) -> String {
        let buffer = &self.drawn;
        let cells = buffer.content().iter();
        let reversed = cells.filter(|cell| cell.modifier.contains(Modifier::REVERSED));
        let text: String = reversed.map(|cell| cell.symbol()).collect();
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// The window as a picture, with the chosen row named below it.
    fn picture(&self) -> String {
        let rows: Vec<String> = self.chosen_rows().iter().map(u16::to_string).collect();
        let rows = if rows.is_empty() {
            "nothing".into()
        } else {
            format!("row {}", rows.join(", "))
        };
        format!("{}\n\nchosen: {rows}", self.text())
    }

    #[track_caller]
    fn shows(&self, text: &str) {
        assert!(
            self.text().contains(text),
            "no {text:?} in\n{}",
            self.text()
        );
    }

    #[track_caller]
    fn hides(&self, text: &str) {
        assert!(!self.text().contains(text), "{text:?} in\n{}", self.text());
    }
}

fn named(name: &str) -> KeyCode {
    match name {
        "Up" => KeyCode::Up,
        "Down" => KeyCode::Down,
        "Left" => KeyCode::Left,
        "Right" => KeyCode::Right,
        "Enter" => KeyCode::Enter,
        "Back" => KeyCode::Backspace,
        "Esc" => KeyCode::Esc,
        "PgUp" => KeyCode::PageUp,
        "PgDn" => KeyCode::PageDown,
        "Home" => KeyCode::Home,
        "End" => KeyCode::End,
        other => panic!("no key {other}"),
    }
}

fn split(tickets: Vec<Ticket>) -> (Vec<Ticket>, Vec<Ticket>) {
    tickets
        .into_iter()
        .partition(|ticket| ticket.standing.is_open())
}

/// One made-up repository with every case from the table of hints and every form of a Text link.
fn made_up() -> Vec<MadeUp> {
    let text = "Both readers have to give the same tickets.\n\n## Notes\n\n- Compare the **order** \
                as well.\n- Leave out `#20`, it is only an example.";
    vec![
        open(10)
            .title("Map: first release")
            .labels(&["wayfinder:map"])
            .blocked_by(&[31]),
        open(11)
            .title("Decide the file format")
            .sub_of(10)
            .labels(&["enhancement"])
            .milestone("v1.0")
            .text(text),
        open(12)
            .title("Choose the test data")
            .sub_of(10)
            .milestone("v1.0"),
        open(13)
            .title("Set up the checks")
            .sub_of(10)
            .assigned()
            .labels(&["ci", "help wanted"]),
        open(14)
            .title("Write the reader")
            .sub_of(10)
            .blocked_by(&[11, 17]),
        open(15)
            .title("Compare both readers")
            .sub_of(10)
            .blocked_by(&[12, 14, 11]),
        open(16)
            .title("Publish the comparison")
            .sub_of(10)
            .blocked_by(&[15]),
        closed(17).title("Collect examples").sub_of(10),
        closed_as(18, Reason::NotPlanned)
            .title("Support a third format")
            .sub_of(10),
        open(20)
            .title("Shorten the help")
            .labels(&["bug"])
            .text("Part of the work in #10."),
        open(21)
            .title("Say which file is damaged, with its full path and the line")
            .labels(&["bug", "help wanted"])
            .text("See owner/repo#20, #12 and https://github.com/owner/repo/issues/11."),
        open(22)
            .title("Drop the old format")
            .text("Blocked by #20")
            .blocked_by(&[18]),
        open(23)
            .title("Move to the new runner")
            .assigned()
            .blocked_by(&[20])
            .text("## Blocked by\n\n- #21"),
        open(24)
            .title("Wait for the private part")
            .unreadable_blockers(1),
        open(25)
            .title("Use the shared library")
            .blocked_elsewhere(elsewhere("other/library", 7, Standing::Open))
            .blocks_elsewhere(elsewhere("other/tool", 8, Standing::Open)),
        open(26).title("Umbrella: old reports").milestone("v1.1"),
        closed(27).title("Remove the first report").sub_of(26),
        closed(28).title("Remove the second report").sub_of(26),
        open(31).title("Agree on the scope").blocked_by(&[24]),
        open(41).title("Rename the option").blocked_by(&[43]),
        open(42).title("Document the option").blocked_by(&[41]),
        open(43).title("Test the option").blocked_by(&[42]),
        open(51).title("Container that blocks its part"),
        open(52)
            .title("Part that waits for its Container")
            .sub_of(51)
            .blocked_by(&[51]),
        open(53)
            .title("Contains tickets elsewhere")
            .subs_elsewhere(1, 1),
        closed(60).title("Write the first version").text("#20"),
    ]
}

fn sent() -> Vec<Ticket> {
    as_sent(made_up())
}

mod flow {
    use super::*;

    /// One above the other, wide enough for everything.
    fn window(made: Vec<MadeUp>) -> Window {
        Window::with(as_sent(made), 120, 36)
    }

    fn chain() -> Vec<MadeUp> {
        vec![
            open(1),
            open(2).blocked_by(&[1]),
            open(3).blocked_by(&[1]),
            open(4).blocked_by(&[2]),
            open(8),
            open(9),
        ]
    }

    #[test]
    fn arrows_and_letters_choose_rows_and_stop_at_the_ends() {
        let mut window = window(chain());
        assert!(window.chosen().starts_with("● #1 "));
        assert!(window.press("j").chosen().starts_with("● #8 "));
        assert!(
            window
                .press("<Down><Down><Down>")
                .chosen()
                .starts_with("● #9 ")
        );
        assert!(window.press("k").chosen().starts_with("● #8 "));
        assert!(window.press("g").chosen().starts_with("● #1 "));
        assert!(window.press("<End>").chosen().starts_with("● #9 "));
        assert!(window.press("<Home><Up>").chosen().starts_with("● #1 "));
    }

    #[test]
    fn the_right_side_is_reached_with_right_and_left_with_left() {
        let mut window = window(chain());
        assert!(window.press("l").chosen().starts_with("● #2 ") || window.chosen().contains("#2"));
        window.shows("▸ ● #1 ");
        assert!(window.press("G").chosen().contains("#4"));
        assert!(window.press("h").chosen().contains("#1 "));
        window.hides("▸ ● #1 ");
    }

    #[test]
    fn right_stays_on_the_left_if_the_ticket_frees_nothing() {
        let mut window = window(chain());
        assert!(window.press("j<Right>").chosen().contains("#8 "));
        window.shows("Frees nothing");
    }

    #[test]
    fn space_pretends_and_u_undoes_and_the_selection_follows() {
        let mut window = window(chain());
        window.press(" ");
        // The first ticket it freed.
        assert!(
            window.chosen().contains("#2 Ticket 2 new"),
            "{}",
            window.chosen()
        );
        window.shows("if closed: #1");
        window.shows("● 4 Ready");
        window.press(" ");
        window.shows("if closed: #1 #2");
        assert!(window.press("u").chosen().contains("#2 "));
        assert!(window.press("u").chosen().contains("#1 "));
        window.hides("if closed");
        assert_eq!(
            window.press("u").wishes.len(),
            2,
            "only the first load was saved"
        );
    }

    #[test]
    fn a_ticket_that_freed_nothing_gives_way_to_the_next_row() {
        let mut window = window(chain());
        assert!(window.press("j ").chosen().contains("#9 "));
        assert!(window.press(" ").chosen().contains("#1 "));
    }

    #[test]
    fn space_on_the_right_changes_nothing_and_says_why() {
        let mut window = window(chain());
        window.press("l<End> ");
        assert!(
            window.bottom().ends_with("#4 still waits for #2"),
            "{}",
            window.bottom()
        );
        window.hides("if closed");
        window.press("<Up>");
        assert!(
            !window.bottom().contains("still waits"),
            "a message stays until the next key"
        );
    }

    #[test]
    fn a_selection_that_was_not_moved_stays_on_the_first_row() {
        let mut window = window(vec![open(5), open(6)]);
        window.refresh(as_sent(vec![open(4), open(5), open(6)]));
        assert!(window.chosen().contains("#4 "));
    }

    #[test]
    fn a_selection_that_was_moved_stays_on_its_ticket() {
        let mut window = window(vec![open(5), open(6)]);
        window.press("j");
        window.refresh(as_sent(vec![
            open(4),
            open(5),
            open(6),
            open(7).blocked_by(&[6]),
        ]));
        assert!(window.chosen().contains("#6 "));
        assert_eq!(window.chosen_rows(), [4], "it is now the first row");
    }

    #[test]
    fn a_chosen_ticket_that_was_closed_gives_way_to_what_it_freed() {
        let mut window = window(chain());
        window.press("jk");
        window.refresh(as_sent(vec![
            closed(1).updated("2026-12-20T00:00:00Z"),
            open(2).blocked_by(&[1]),
            open(3).blocked_by(&[1]),
            open(4).blocked_by(&[2]),
            open(8),
        ]));
        assert!(window.chosen().contains("#2 "), "{}", window.chosen());
    }

    #[test]
    fn the_page_keys_scroll_the_right_side() {
        let text: String = (1..80)
            .map(|line| format!("Line {line} of the text\n"))
            .collect();
        let mut window = window(vec![open(1).text(&text), open(2).blocked_by(&[1])]);
        window.shows("Line 1 of");
        window.shows("more text");
        window.press("<PgDn><PgDn><PgDn><PgDn>");
        window.shows("Line 79 of");
        window.hides("more text");
        assert!(window.chosen().contains("#1 "));
        window.press_one(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL));
        window.hides("Line 79 of");
        window.press("<PgUp><PgUp><PgUp><PgUp>");
        window.shows("● #1 Ticket 1");
        // Where nothing can be chosen, the choice goes back to the left.
        window.press("l<PgDn><PgDn>");
        assert_eq!(window.chosen_rows().len(), 1);
        assert!(window.chosen().contains("#1 "));
    }

    #[test]
    fn a_cycle_and_the_number_of_blocked_tickets_end_the_list() {
        let mut window = Window::with(sent(), 60, 16);
        window.press("G");
        window.shows("○ 10 more are Blocked");
        window.shows("Cycle: #41 #42 #43 wait for each other");
    }

    #[test]
    fn the_first_ticket_of_a_container_brings_its_heading_into_sight() {
        let mut window = Window::with(sent(), 60, 16);
        window.press("Gg");
        window.shows("▣ #10 Map: first release");
        window.press("jjj");
        window.shows("No Container");
    }

    #[test]
    fn the_sides_stand_beside_each_other_from_100_columns() {
        let beside = |columns| {
            let window = Window::with(sent(), columns, 24);
            window.lines()[2].contains('│')
        };
        assert!(!beside(99));
        assert!(beside(100));
    }

    #[test]
    fn above_each_other_the_list_takes_at_most_half() {
        let window = Window::with(sent(), 60, 16);
        let line = window
            .lines()
            .iter()
            .position(|line| line.starts_with("────"))
            .unwrap();
        assert_eq!(line, 1 + 14 / 2);
    }
}

mod limiting {
    use super::*;

    #[test]
    fn the_list_switches_values_on_and_off_at_once() {
        let mut window = Window::with(sent(), 120, 36);
        window.press("L");
        window.shows("Show everything");
        assert!(window.press("bug<Enter>").chosen().contains("[x] bug"));
        window.press("<Back><Back><Back>help w<Enter><Esc>");
        window.shows("Only: bug + help wanted · 1 of 8");
        assert!(window.chosen().contains("#21 "));
        window.press("L<Enter><Esc>");
        window.hides("Only:");
    }

    #[test]
    fn a_limit_that_leaves_nothing_says_so() {
        let mut window = Window::with(
            as_sent(vec![open(1), open(2).milestone("v1.4.0").blocked_by(&[1])]),
            120,
            36,
        );
        window.press("Lv1.4<Enter><Esc>");
        window.shows("Nothing to start with v1.4.0. 1 blocked.");
        window.press("<Enter> ojl");
        assert!(window.app.web.is_none());
    }

    #[test]
    fn a_pretence_that_frees_a_ticket_outside_is_counted() {
        let mut window = Window::with(
            as_sent(vec![open(1).labels(&["bug"]), open(2).blocked_by(&[1])]),
            120,
            36,
        );
        window.press("Lbug<Enter><Esc> ");
        window.shows("Only: bug · 0 of 1 · 1 new outside");
    }

    #[test]
    fn a_limit_survives_a_refresh_and_a_visit_to_the_web() {
        let mut window = Window::with(sent(), 120, 36);
        window.press("Lbug<Enter><Esc><Enter><Esc>");
        window.shows("Only: bug · 2 of 8");
        window.refresh(as_sent(vec![open(1)]));
        window.shows("Only: bug · 0 of 1");
        assert!(window.press("Lbug").chosen().contains("[x] bug"));
    }
}

mod the_web {
    use super::*;

    /// #5 with something on every side.
    fn around() -> Vec<MadeUp> {
        let mut made = vec![
            open(1),
            open(2),
            open(3),
            open(5).sub_of(1).blocked_by(&[2, 3]).text("#30 #31"),
            open(6).blocked_by(&[5]),
            open(7).blocked_by(&[6]),
            open(30),
            open(31),
        ];
        made.extend((10..17).map(|number| open(number).sub_of(5)));
        made
    }

    fn at_5() -> Window {
        let mut window = Window::with(as_sent(around()), 120, 36);
        window.press("/5<Enter>");
        window
    }

    #[test]
    fn arrows_lead_from_the_centre_to_each_side_and_back() {
        let mut window = at_5();
        assert!(window.chosen().contains("#5 Container"));
        for (there, number, back) in [
            ("<Left>", "#2 ", "<Right>"),
            ("<Right>", "#6 ", "<Left>"),
            ("<Up>", "#1 ", "<Down>"),
            ("<Down>", "#10 ", "<Up>"),
        ] {
            assert!(
                window.press(there).chosen().contains(number),
                "{}",
                window.chosen()
            );
            assert!(window.press(back).chosen().contains("#5 Container"));
        }
        assert!(window.press("hj").chosen().contains("#3 "));
        assert!(window.press("jk").chosen().contains("#2 "));
        assert!(window.press("G").chosen().contains("#3 "));
    }

    #[test]
    fn all_four_arrows_move_in_the_panels() {
        // The sub-tickets stand in two columns: 10 11 / 12 13 / 14 15 / 16.
        let mut window = at_5();
        assert!(window.press("jl").chosen().contains("#11 "));
        assert!(window.press("j").chosen().contains("#13 "));
        assert!(window.press("h").chosen().contains("#12 "));
        assert!(window.press("jj").chosen().contains("#16 "));
        assert!(window.press("gljj").chosen().contains("#15 "));
        assert!(
            window.press("j").chosen().contains("#16 "),
            "the last row is shorter"
        );
        assert!(
            window.press("gll").chosen().contains("#30 "),
            "across the edge"
        );
        assert!(window.press("l").chosen().contains("#31 "));
        assert!(window.press("hh").chosen().contains("#11 "));
        assert!(window.press("k").chosen().contains("#5 Container"));
    }

    #[test]
    fn down_leads_to_the_text_links_if_there_are_no_sub_tickets() {
        let mut window = Window::with(as_sent(vec![open(1).text("#2"), open(2)]), 120, 36);
        assert!(window.press("<Enter>j").chosen().contains("#2 "));
    }

    #[test]
    fn only_enter_moves_the_centre_and_backspace_leads_back() {
        let mut window = at_5();
        window.press("<Right><Enter>");
        window.shows("┃ ○ #6  Blocked");
        window.shows("#5 Ticket 5 «");
        window.press("<Right><Enter>");
        window.shows("┃ ○ #7  Blocked");
        window.press("<Back>");
        window.shows("┃ ○ #6  Blocked");
        assert!(
            window.chosen().contains("#7 "),
            "the choice is where you came from"
        );
        window.press("<Back>");
        window.shows("┃ ▣ #5  Container");
        window.press("<Back>");
        window.shows("What can start now");
    }

    #[test]
    fn escape_leads_straight_to_the_flow_as_it_was_left() {
        let mut window = Window::with(as_sent(around()), 120, 36);
        window.press("jj");
        let before = window.picture();
        window.press("<Enter><Right><Enter>");
        assert_ne!(window.press("/7<Enter>").picture(), before);
        assert_eq!(window.press("<Esc>").picture(), before);
        assert_eq!(
            window.press("<Esc><Back>").picture(),
            before,
            "both stay silent in the Flow"
        );
    }

    #[test]
    fn a_number_says_how_many_tickets_lie_beyond() {
        let window = at_5();
        window.shows("#6 Ticket 6 › 1");
    }

    #[test]
    fn a_ticket_in_another_repository_cannot_become_the_centre() {
        let mut window = Window::with(sent(), 120, 36);
        window.press("/25<Enter><Left>");
        window.shows("other/library#7 Ticket 7 of other");
        window.press("<Enter>");
        window.shows("┃ ○ #25");
        let say = "other/library#7 is in another repository, o opens it in the browser";
        assert!(window.bottom().ends_with(say));
        window.press("o");
        let name = Name {
            elsewhere: Some("other/library".into()),
            number: 7,
        };
        let address = "https://github.com/other/library/issues/7".to_owned();
        assert_eq!(window.wishes.last(), Some(&Wish::Browse(name, address)));
    }

    #[test]
    fn keys_of_the_flow_say_where_they_work() {
        let mut window = at_5();
        for (key, name) in [(" ", "Space"), ("u", "u"), ("L", "L")] {
            window.press(key);
            let say = format!("{name} works in the Flow");
            assert!(window.bottom().ends_with(&say), "{}", window.bottom());
        }
    }

    #[test]
    fn a_pretended_ticket_is_closed_here_too() {
        let mut window = Window::with(as_sent(vec![open(1), open(2).blocked_by(&[1])]), 120, 36);
        window.press(" /2<Enter>");
        window.shows("◇ #1 Ticket 1");
        window.shows("┃ ● #2  Ready");
        window.shows("if closed: #1");
    }

    #[test]
    fn the_heading_counts_only_what_is_freed() {
        let heading = |made: Vec<MadeUp>, number: u64| {
            let mut window = Window::with(as_sent(made), 120, 36);
            window.press(&format!("/{number}<Enter>"));
            let lines = window.lines();
            let line = lines.iter().find(|line| line.contains("Free")).unwrap();
            line[line.find("Free").unwrap()..].to_owned()
        };
        let far = elsewhere("other/tool", 8, Standing::Open);
        assert_eq!(
            heading(vec![open(1).blocks_elsewhere(far)], 1),
            "Frees nothing · 1 only waits"
        );
        let some = vec![
            open(1),
            open(2).blocked_by(&[1]),
            open(3).blocked_by(&[1]),
            open(4).sub_of(3),
            closed(5).blocked_by(&[1]),
        ];
        assert_eq!(heading(some, 1), "Frees 1 · 1 only waits · 1 closed");
        let over = vec![
            closed(1),
            open(2).blocked_by(&[1]),
            closed(3).blocked_by(&[1]),
        ];
        assert_eq!(heading(over, 1), "Freed 2 · 1 closed");
    }

    #[test]
    fn the_title_in_the_centre_has_three_lines_in_every_window() {
        let title = "Say which file is damaged and where, with the line";
        for (columns, rows) in [(60, 16), (80, 24), (120, 36)] {
            let made = vec![open(1).title(title).sub_of(2).text("#3"), open(2), open(3)];
            let mut window = Window::with(as_sent(made), columns, rows);
            window.press("/1<Enter>");
            let inside: Vec<String> = window
                .lines()
                .iter()
                .filter_map(|line| line.split('┃').nth(1).map(|text| text.trim().to_owned()))
                .collect();
            assert_eq!(inside.len(), 4, "{}", window.text());
            assert_eq!(inside[1..].join(" ").trim(), title);
        }
    }

    #[test]
    fn a_container_elsewhere_keeps_the_reason_it_was_closed_for() {
        let container = elsewhere("other/repo", 5, Standing::Closed(Reason::NotPlanned));
        let made = vec![open(1).sub_of_elsewhere(container)];
        let mut window = Window::with(as_sent(made), 120, 36);
        window.shows("part of ✗ other/repo#5");
        window.press("<Enter>");
        window.shows("part of ✗ other/repo#5");
        window.shows("✗ other/repo#5 Ticket 5");
    }

    #[test]
    fn sub_tickets_elsewhere_are_a_count() {
        let mut window = Window::with(sent(), 120, 36);
        window.press("/53<Enter>");
        window.shows("Contains 2 · 2 not shown");
        assert!(
            window.press("j").chosen().contains("#53"),
            "there is nothing to choose"
        );
    }

    #[test]
    fn blockers_you_cannot_see_have_a_heading() {
        let mut window = Window::with(sent(), 120, 36);
        window.press("/24<Enter>");
        window.shows("Waits for 1 you cannot see");
    }

    #[test]
    fn a_long_side_scrolls_with_the_selection() {
        let mut made: Vec<MadeUp> = (1..=30).map(open).collect();
        made.push(open(40).blocked_by(&(1..=30).collect::<Vec<_>>()));
        let mut window = Window::with(as_sent(made), 80, 24);
        window.press("/40<Enter><Left>");
        window.shows("▼ ");
        for number in 2..=30 {
            assert!(window.press("j").chosen().contains(&format!("#{number} ")));
        }
        window.hides("▼ ");
    }

    #[test]
    fn a_chosen_neighbour_that_is_gone_gives_way_to_the_next_one() {
        let mut window = at_5();
        window.press("<Left>");
        let without = |gone: &[u64]| {
            let mut sent = as_sent(around());
            sent.retain(|ticket| !gone.contains(&ticket.number));
            for ticket in &mut sent {
                ticket
                    .blocked_by
                    .retain(|link| !gone.contains(&link.name.number));
            }
            sent
        };
        window.refresh(without(&[2]));
        assert!(window.chosen().contains("#3 "));
        window.refresh(without(&[2, 3]));
        assert!(window.chosen().contains("#5 Container"));
    }

    #[test]
    fn a_centre_that_is_gone_gives_way_to_the_nearest_one_before() {
        let mut window = Window::with(as_sent(vec![open(1), open(2), open(3)]), 120, 36);
        window.press("/1<Enter>/2<Enter>/3<Enter>");
        window.refresh(as_sent(vec![open(1)]));
        window.shows("┃ ● #1  Ready");
        assert!(window.bottom().ends_with("#3 no longer exists here"));
        window.refresh(as_sent(vec![open(4)]));
        window.shows("What can start now");
        assert!(window.bottom().ends_with("#1 no longer exists here"));
    }

    #[test]
    fn an_older_closed_ticket_is_fetched_when_it_becomes_the_centre() {
        let sent = as_sent(vec![
            closed(1).title("The old one"),
            open(2).blocked_by(&[1]),
        ]);
        let mut window = Window::empty(120, 36, Look::new(false));
        window.open(vec![sent[1].clone()]);
        window.closed(vec![], true);
        window.press("<Enter><Left><Enter>");
        assert_eq!(window.wishes.last(), Some(&Wish::Fetch(1)));
        window.shows("┃ ✓ #1  loading");
        window.shows("┃ The old one");
        let problem = Problem::NoNetwork { repo: REPO.into() };
        window.news(News::OneFailed(1, problem));
        window.shows("┃ ✓ #1  not loaded");
        assert!(
            window
                .bottom()
                .ends_with("#1 could not be loaded: no network")
        );
        window.press("<Enter>");
        window.news(News::One(Box::new(sent[0].clone())));
        window.shows("┃ ✓ #1  Closed");
        window.shows("#2 Ticket 2 «");
    }
}

mod searching {
    use super::*;

    #[test]
    fn letters_are_text_and_only_real_arrows_move() {
        let mut window = Window::with(sent(), 120, 36);
        window.press("/jkq?r");
        window.shows("Find: jkq?r");
        window.shows("nothing found");
        assert_eq!(window.wishes.len(), 2);
        window.press("<Back><Back><Back><Back><Back>the re<Down>");
        assert_eq!(window.chosen_rows().len(), 1);
        assert!(window.press("<Esc>").text().contains("What can start now"));
    }

    #[test]
    fn it_leads_from_the_flow_to_the_web_and_back() {
        let mut window = Window::with(sent(), 120, 36);
        window.press("/#16<Enter>");
        window.shows("┃ ○ #16  Blocked");
        window.press("<Back>");
        window.shows("What can start now");
    }

    #[test]
    fn it_says_which_closed_tickets_are_missing() {
        let mut window = Window::empty(120, 36, Look::new(false));
        window.open(as_sent(vec![open(1)]));
        window.press("/");
        window.shows("closed tickets still loading");
        window.closed(vec![], true);
        window.shows("older closed tickets not searched");
        window.closed(vec![], false);
        window.hides("not searched");
    }

    #[test]
    fn a_number_that_is_not_loaded_is_looked_up() {
        let mut window = Window::empty(120, 36, Look::new(false));
        window.open(as_sent(vec![open(1), open(1230)]));
        window.closed(vec![], true);
        window.press("/123<Enter>");
        assert_eq!(window.wishes.last(), Some(&Wish::Fetch(123)));
        window.shows("#123 loading");
        window.news(News::NoTicket(123));
        window.shows("#123 is not a ticket");
        window.press("<Enter>");
        window.news(News::One(Box::new(as_sent(vec![closed(123)]).remove(0))));
        window.shows("┃ ✓ #123  Closed");
    }

    #[test]
    fn a_ticket_that_arrives_after_the_search_was_closed_changes_nothing() {
        let mut window = Window::empty(120, 36, Look::new(false));
        window.open(as_sent(vec![open(1)]));
        window.press("/123<Enter><Esc>");
        window.news(News::One(Box::new(as_sent(vec![closed(123)]).remove(0))));
        window.shows("What can start now");
    }
}

mod keys {
    use super::*;

    #[test]
    fn q_and_control_c_quit() {
        let control_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
        for before in ["", "<Enter>", "?"] {
            let mut window = Window::with(sent(), 120, 36);
            window.press(before).press("q");
            assert_eq!(window.wishes.last(), Some(&Wish::Quit));
        }
        for before in ["/some", "Lbug", "?"] {
            let mut window = Window::with(sent(), 120, 36);
            window.press(before).press_one(control_c);
            assert_eq!(window.wishes.last(), Some(&Wish::Quit));
        }
        let mut loading = Window::empty(120, 36, Look::new(false));
        loading.press("jr?/");
        assert_eq!(loading.wishes, []);
        loading.press("q");
        assert_eq!(loading.wishes, [Wish::Quit]);
    }

    #[test]
    fn r_refreshes_and_o_opens_the_browser_in_both_views() {
        let mut window = Window::with(sent(), 120, 36);
        window.wishes.clear();
        window.press("ro<Enter>roho");
        let browse = |number| {
            let address = format!("https://github.com/owner/repo/issues/{number}");
            Wish::Browse(Name::here(number), address)
        };
        // #11 waits for nothing, so the choice stays on the centre.
        let expected = [
            Wish::Refresh,
            browse(11),
            Wish::Refresh,
            browse(11),
            browse(11),
        ];
        assert_eq!(window.wishes, expected);
        window.news(News::Browsed(Err(
            "https://github.com/owner/repo/issues/11".into(),
        )));
        assert!(
            window
                .bottom()
                .ends_with("https://github.com/owner/repo/issues/11")
        );
    }

    #[test]
    fn help_lists_every_key_of_its_view_and_closes() {
        for (view, close, title) in [
            ("", "?", "Keys of the Flow"),
            ("<Enter>", "<Esc>", "Keys of the Web"),
        ] {
            let mut window = Window::with(sent(), 120, 50);
            window.press(view);
            let before = window.picture();
            window.press("?");
            window.shows(title);
            for key in [
                "Enter", "PgUp", "Ctrl+U", "Home", "/", "o ", "r ", "q ", "Ctrl+C",
            ] {
                window.shows(key);
            }
            window.shows("The ticket that frees the most in total comes first.");
            assert_eq!(window.press(close).picture(), before);
        }
    }

    #[test]
    fn a_long_help_can_be_scrolled() {
        let mut window = Window::with(sent(), 60, 16);
        window.press("?");
        window.shows("more");
        window.hides("through a pretence");
        window.press("G");
        window.shows("through a pretence");
        window.press("<Home>");
        window.shows("Choose a ticket");
    }

    #[test]
    fn a_window_that_is_too_small_knows_only_two_keys_and_forgets_nothing() {
        let mut window = Window::with(sent(), 120, 36);
        window.press("jj<Enter>");
        let before = window.picture();
        window.resize(52, 14);
        assert_eq!(
            window.text().trim_end(),
            "Window too small: 52 x 14, needs 60 x 16"
        );
        window.press("<Esc>j/?r");
        window.resize(120, 36);
        assert_eq!(window.picture(), before);
        window.resize(60, 15);
        window.press("q");
        assert_eq!(window.wishes.last(), Some(&Wish::Quit));
    }
}

mod bars {
    use super::*;

    fn header(columns: u16, keys: &str) -> String {
        let mut window = Window::with(sent(), columns, 24);
        window.press(keys);
        window.lines()[0].clone()
    }

    #[test]
    fn the_header_gets_shorter_in_a_fixed_order() {
        let long = "owner/repo   ● 7 Ready   ◐ 1 In progress   ○ 9 Blocked   if closed: #11 #13";
        assert_eq!(
            header(120, " <Home>jj "),
            long.replace("7 Ready", "6 Ready")
        );
        assert_eq!(header(75, " <Home>jj "), long.replace("7 Ready", "6 Ready"));
        let tickets =
            "owner/repo   ● 6 Ready   ◐ 1 In progress   ○ 9 Blocked   if closed: 2 tickets";
        assert!(look::width(tickets) > 75);
        assert_eq!(
            header(74, " <Home>jj "),
            "owner/repo   ● 6   ◐ 1   ○ 9   if closed: 2 tickets"
        );
    }

    #[test]
    fn at_last_the_owner_goes() {
        let app = App {
            repo: "a-very-long-owner/a-very-long-repository".into(),
            ..App::new(REPO, None, Look::new(false))
        };
        assert!(app.header(60).to_string().starts_with("a-very-long-owner/"));
        assert!(
            app.header(50)
                .to_string()
                .starts_with("a-very-long-repository   ● 0")
        );
    }

    #[test]
    fn the_header_is_the_same_in_both_views_and_under_a_limit() {
        let flow = header(120, "");
        assert_eq!(header(120, "<Enter>"), flow);
        assert_eq!(header(120, "Lbug<Enter><Esc>"), flow);
    }

    fn bottom(columns: usize, status: Status, message: Option<&str>) -> String {
        let mut window = Window::with(sent(), 120, 36);
        window.app.status = status;
        window.app.message = message.map(String::from);
        let line = window.app.bottom_line(columns, &now()).to_string();
        assert!(look::width(&line) <= columns);
        line.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    fn status(failed: Option<&str>) -> Status {
        Status {
            updated: Some(NOW),
            failed: failed.map(String::from),
            ..Status::default()
        }
    }

    #[test]
    fn hints_go_one_by_one_down_to_the_help_then_the_age_gets_shorter() {
        let line = |columns| bottom(columns, status(None), None);
        let updated = "owner/repo · updated 14:05";
        assert_eq!(
            line(120),
            format!("{updated} Enter Web · Space pretend closed · / find · ? help · q quit")
        );
        assert_eq!(
            line(80),
            format!("{updated} Enter Web · Space pretend closed · / find · ? help")
        );
        assert_eq!(line(60), format!("{updated} Enter Web · ? help"));
        assert_eq!(line(40), format!("{updated} ? help"));
        assert_eq!(line(30), "owner/repo · 14:05 ? help");
    }

    #[test]
    fn a_message_replaces_the_hints_and_ends_in_dots_if_it_is_too_long() {
        let message = "other/repo#12 is in another repository, o opens it in the browser";
        let line = |columns| bottom(columns, status(None), Some(message));
        assert_eq!(line(120), format!("owner/repo · updated 14:05 {message}"));
        assert_eq!(line(86), format!("owner/repo · 14:05 {message}"));
        assert_eq!(
            line(60),
            "owner/repo · 14:05 other/repo#12 is in another repository,…"
        );
    }

    #[test]
    fn a_failed_refresh_never_disappears_but_its_reason_may() {
        let line = |columns| bottom(columns, status(Some("no network")), None);
        assert!(line(120).starts_with("owner/repo · updated 14:05 · refresh failed: no network "));
        assert_eq!(
            line(60),
            "owner/repo · 14:05 · refresh failed: no network ? help"
        );
        assert_eq!(line(45), "owner/repo · 14:05 · refresh failed ? help");
        let mut window = Window::with(sent(), 60, 16);
        window.app.status = status(Some("not logged in, run gh auth login"));
        window.press("<Enter> ");
        window.shows("refresh failed");
    }

    #[test]
    fn the_age_has_a_date_if_it_was_not_today() {
        let old = Status {
            updated: Some(NOW - 2 * 86_400),
            ..Status::default()
        };
        assert!(bottom(120, old, None).starts_with("owner/repo · updated 2026-12-24 14:05 "));
    }

    #[test]
    fn a_refresh_shows_while_it_runs_and_what_became_of_it() {
        let mut window = Window::with(sent(), 120, 36);
        window.news(News::Refreshing);
        window.shows("updated 14:05 · refreshing");
        window.news(News::Failed(Problem::NotLoggedIn));
        window.shows("updated 14:05 · refresh failed: not logged in, run gh auth login");
        window.hides("refreshing");
        window.refresh(sent());
        window.hides("refresh failed");
    }
}

mod starting {
    use super::*;

    #[test]
    fn the_first_load_says_how_far_it_is() {
        let mut window = Window::empty(120, 36, Look::new(false));
        assert_eq!(window.lines()[0], "Loading tickets of owner/repo");
        window.news(News::Progress {
            loaded: 300,
            total: 1_110,
        });
        assert_eq!(
            window.lines()[0],
            "Loading tickets of owner/repo · 300 of 1,110"
        );
        window.news(News::Progress {
            loaded: 40,
            total: 40,
        });
        assert_eq!(window.lines()[0], "Loading tickets of owner/repo");
    }

    #[test]
    fn closed_tickets_may_arrive_first() {
        let mut window = Window::empty(120, 36, Look::new(false));
        window.closed(as_sent(vec![closed(1)]), false);
        window.shows("Loading tickets");
        window.open(as_sent(vec![open(2)]));
        window.shows("● #2 Ticket 2");
    }

    #[test]
    fn a_failure_ends_the_tool_only_if_there_is_nothing_to_show() {
        let problem = Problem::NoNetwork { repo: REPO.into() };
        let mut window = Window::empty(120, 36, Look::new(false));
        window.news(News::Failed(problem.clone()));
        assert_eq!(window.wishes, [Wish::End(problem.clone())]);
        let mut window = Window::with(sent(), 120, 36);
        window.wishes.clear();
        window.news(News::Failed(problem));
        assert_eq!(window.wishes, []);
        window.shows("● #11 Decide the file format");
    }

    #[test]
    fn closed_tickets_that_fail_first_do_not_end_the_tool() {
        let problem = Problem::NoNetwork { repo: REPO.into() };
        let mut window = Window::empty(120, 36, Look::new(false));
        window.news(News::ClosedFailed(problem));
        assert_eq!(window.wishes, []);
        window.shows("Loading tickets");
        window.open(as_sent(vec![open(2)]));
        window.shows("● #2 Ticket 2");
        window.shows("updated 14:05 · refresh failed: no network");
        window.closed(vec![], false);
        window.hides("refresh failed");
    }

    #[test]
    fn a_lost_repository_ends_the_tool_even_with_tickets() {
        for problem in [
            Problem::RepoNotFound { repo: REPO.into() },
            Problem::IssuesOff {
                repo: REPO.into(),
                fork_of: None,
            },
        ] {
            let mut window = Window::with(sent(), 120, 36);
            window.news(News::Failed(problem.clone()));
            assert_eq!(window.wishes.last(), Some(&Wish::End(problem)));
        }
    }

    #[test]
    fn an_empty_list_says_why_and_what_helps() {
        let text = |open: Vec<MadeUp>, closed: Option<Vec<MadeUp>>, keys: &str| {
            let mut window = Window::empty(120, 36, Look::new(false));
            window.open(as_sent(open));
            if let Some(closed) = closed {
                window.closed(as_sent(closed), false);
            }
            window.press(keys);
            assert_eq!(window.chosen_rows(), [] as [u16; 0]);
            window.press("<Enter> ojl<Right>g");
            assert!(window.app.web.is_none() && window.app.message.is_none());
            let line = window.lines()[2].clone();
            line.split('│').next().unwrap().trim_end().to_owned()
        };
        assert_eq!(
            text(vec![], Some(vec![]), ""),
            "owner/repo has no tickets yet. r looks again."
        );
        assert_eq!(
            text(vec![], Some((1..=163).map(closed).collect()), ""),
            "No open tickets. 163 closed, / finds them."
        );
        assert_eq!(
            text(vec![], None, ""),
            "No open tickets. Closed tickets still loading."
        );
        assert_eq!(
            text(vec![open(1).unreadable_blockers(1)], Some(vec![]), ""),
            "Nothing to start. 1 blocked, / finds them."
        );
        assert_eq!(
            text(vec![open(1)], Some(vec![]), " "),
            "Nothing left to start. u undoes the last pretence."
        );
    }

    #[test]
    fn cycles_stay_below_an_empty_list() {
        let ring = vec![
            open(1).blocked_by(&[3]),
            open(2).blocked_by(&[1]),
            open(3).blocked_by(&[2]),
        ];
        let window = Window::with(as_sent(ring), 120, 36);
        window.shows("Nothing to start. 3 blocked, / finds them.");
        window.shows("! Cycle: #1 #2 #3 wait for each other");
    }

    #[test]
    fn saved_tickets_are_there_at_once_and_fresh_ones_replace_them() {
        let folder = std::env::temp_dir().join(format!("gh-spinne-app-{}", std::process::id()));
        let saved = crate::loading::saved::Saved::new(Some(folder), REPO);
        let sent = as_sent(vec![open(5)]);
        saved
            .write(&times_at(NOW - 60), ClosedTickets::All, &sent)
            .unwrap();
        let content = saved.read(std::time::SystemTime::now());
        let mut app = App::new(REPO, content, Look::new(false));
        assert_eq!(app.flow.chosen(), Some(5));
        assert!(
            app.bottom_line(120, &now())
                .to_string()
                .contains("updated 14:04")
        );
        let open = Open {
            tickets: as_sent(vec![open(6)]),
            repo: REPO.into(),
        };
        let wish = app.news(News::Refreshed {
            open,
            changed: vec![],
            times: times_at(NOW),
        });
        assert_eq!(
            (app.flow.chosen(), wish),
            (Some(6), Some(Wish::Keep(times_at(NOW))))
        );
    }
}

/// What both views look like. A wanted change is accepted with `cargo insta review` or
/// `INSTA_UPDATE=always cargo test`, and goes into the same commit.
mod pictures {
    use super::*;

    const SIZES: [(u16, u16); 4] = [(60, 16), (80, 24), (100, 24), (120, 36)];

    /// Compares the window with its picture, and checks it with colours as well.
    fn check(name: &str, size: (u16, u16), tickets: Vec<Ticket>, act: impl Fn(&mut Window)) {
        let draw = |look| {
            let mut window = Window::looking(tickets.clone(), size.0, size.1, look);
            act(&mut window);
            window
        };
        let plain = draw(Look::new(false));
        let cells = plain.drawn.content();
        assert!(
            cells
                .iter()
                .all(|cell| cell.fg == Color::Reset && cell.bg == Color::Reset)
        );
        assert_eq!(draw(Look::new(true)).picture(), plain.picture());
        insta::assert_snapshot!(format!("{name}_{}x{}", size.0, size.1), plain.picture());
    }

    #[test]
    fn of_the_flow() {
        for size in SIZES {
            check("flow", size, sent(), |_| {});
        }
    }

    #[test]
    fn of_the_web() {
        for size in SIZES {
            check("web", size, sent(), |window| {
                _ = window.press("/15<Enter><Left>")
            });
        }
    }

    #[test]
    fn of_a_window_that_is_too_small() {
        check("too_small", (59, 16), sent(), |_| {});
    }

    #[test]
    fn of_what_lies_over_the_view() {
        for size in [(80, 24), (120, 36)] {
            check("help", size, sent(), |window| _ = window.press("?"));
            check("search", size, sent(), |window| {
                _ = window.press("/the re<Down>")
            });
            check("limit", size, sent(), |window| {
                _ = window.press("Lbug<Enter><Back><Back><Back>")
            });
        }
    }

    #[test]
    fn of_a_limit_with_a_pretended_ticket() {
        check("flow_limited", (100, 24), sent(), |window| {
            window.press(" Lv1.0<Enter><Esc>j<Right>");
        });
    }

    #[test]
    fn of_a_crowded_centre() {
        let mut made: Vec<MadeUp> = (1..=14).map(open).collect();
        made.push(closed(15).title("Closed blocker"));
        made.push(
            open(40)
                .title("Crowded")
                .blocked_by(&(1..=15).collect::<Vec<_>>())
                .text("#60 #61 #62"),
        );
        made.extend(
            (41..=52).map(|n| open(n).title("Waits for the crowded one").blocked_by(&[40])),
        );
        made.extend((70..=99).map(|number| {
            let sub = if number > 94 {
                closed(number)
            } else {
                open(number)
            };
            sub.sub_of(40).title("One of many sub-tickets")
        }));
        made.extend((60..=62).map(open));
        check("web_crowded", (80, 24), as_sent(made), |window| {
            window.press("/40<Enter>jjjjj");
        });
    }

    #[test]
    fn of_the_first_load() {
        let mut window = Window::empty(80, 24, Look::new(false));
        window.news(News::Progress {
            loaded: 300,
            total: 1_110,
        });
        insta::assert_snapshot!("loading_80x24", window.picture());
    }

    #[test]
    fn of_a_failed_refresh() {
        check("refresh_failed", (80, 24), sent(), |window| {
            window.news(News::Failed(Problem::NoNetwork { repo: REPO.into() }));
        });
    }

    #[test]
    fn of_a_repository_without_open_tickets() {
        let tickets = as_sent((1..=163).map(closed).collect());
        check("no_open_tickets", (80, 24), tickets, |_| {});
    }

    #[test]
    fn small_windows_are_filled_and_larger_ones_keep_the_view_around() {
        let is_whole = |columns, rows| {
            let mut window = Window::with(sent(), columns, rows);
            window.press("?");
            window.lines()[0].starts_with("Keys of the Flow")
        };
        assert!(is_whole(99, 24) && is_whole(100, 23));
        assert!(!is_whole(100, 24));
    }
}

mod random {
    use super::*;

    /// The same numbers in every run, so that a failure comes from a change and not from luck.
    struct Dice(u64);

    impl Dice {
        fn below(&mut self, count: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 % count as u64) as usize
        }
    }

    /// Tickets with links in all directions, rings included.
    fn tangled(dice: &mut Dice) -> Vec<Ticket> {
        let count = 2 + dice.below(40);
        let mut made = vec![];
        for number in 1..=count as u64 {
            let mut one = if dice.below(4) == 0 {
                closed(number)
            } else {
                open(number)
            };
            for _ in 0..dice.below(4) {
                let blocker = 1 + dice.below(count) as u64;
                if blocker != number {
                    one = one.blocked_by(&[blocker]);
                }
            }
            if number > 1 && dice.below(3) == 0 {
                one = one.sub_of(1 + dice.below(number as usize - 1) as u64);
            }
            if dice.below(5) == 0 {
                one = one.assigned();
            }
            if dice.below(9) == 0 {
                one = one.unreadable_blockers(1).subs_elsewhere(dice.below(2), 1);
            }
            if dice.below(9) == 0 {
                one = one.blocked_elsewhere(elsewhere("other/repo", 3, Standing::Open));
            }
            let text = format!(
                "#{} Blocked by\nBlocked by #{}",
                dice.below(count),
                dice.below(count)
            );
            made.push(
                one.text(&text)
                    .labels(&[["bug", "help", "日本語"][dice.below(3)]]),
            );
        }
        as_sent(made)
    }

    /// Names the keys if a check fails.
    struct Record(String);

    impl Drop for Record {
        fn drop(&mut self) {
            if std::thread::panicking() {
                eprintln!("keys: {}", self.0);
            }
        }
    }

    /// How many rows are chosen: one wherever there is something to choose.
    fn choices(window: &Window) -> usize {
        let app = &window.app;
        let has_any = match &app.over {
            _ if app.is_too_small() => false,
            Some(Over::Help(_)) => false,
            Some(_) => !window.text().contains("nothing found"),
            None => app.web.is_some() || app.flow.has_rows(),
        };
        usize::from(has_any)
    }

    fn play(seed: u64) {
        const KEYS: [&str; 34] = [
            "<Up>", "<Down>", "<Left>", "<Right>", "h", "j", "k", "l", "j", "l", "g", "G",
            "<Enter>", "<Enter>", "<Back>", "<Esc>", " ", " ", "u", "L", "<PgUp>", "<PgDn>", "/",
            "1", "2", "b", "o", "r", "?", "<Down>", "<Down>", "<Right>", "日", "<Home>",
        ];
        const SIZES: [(u16, u16); 7] = [
            (60, 16),
            (61, 17),
            (80, 24),
            (99, 23),
            (100, 24),
            (120, 36),
            (200, 60),
        ];
        let mut dice = Dice(seed * 7_919 + 1);
        let mut current = if seed.is_multiple_of(2) {
            sent()
        } else {
            tangled(&mut dice)
        };
        let (columns, rows) = SIZES[dice.below(SIZES.len())];
        let mut window = Window::with(current.clone(), columns, rows);
        let mut record = Record(format!("{seed} at {columns}x{rows}: "));
        for _ in 0..40 {
            match dice.below(30) {
                0 => {
                    record.0 += "(refresh)";
                    let gone = dice.below(current.len());
                    if current.len() > 1 {
                        current.remove(gone);
                    }
                    window.refresh(current.clone());
                }
                1 => {
                    let (columns, rows) = SIZES[dice.below(SIZES.len())];
                    record.0 += &format!("({columns}x{rows})");
                    window.resize(columns, rows);
                }
                _ => {
                    let key = KEYS[dice.below(KEYS.len())];
                    record.0 += key;
                    window.press(key);
                }
            }
            let chosen = window.chosen_rows().len();
            assert_eq!(chosen, choices(&window), "\n{}", window.picture());
        }
    }

    #[test]
    fn no_sequence_of_keys_breaks_anything_or_hides_the_chosen_row() {
        let cores = std::thread::available_parallelism().map_or(4, usize::from) as u64;
        std::thread::scope(|scope| {
            for core in 0..cores {
                scope.spawn(move || (core..500).step_by(cores as usize).for_each(play));
            }
        });
    }
}

#[test]
fn very_many_tickets_are_calculated_and_drawn() {
    let made = (1..=20_000).map(|number| {
        let one = if number % 5 == 0 {
            closed(number)
        } else {
            open(number)
        };
        let one = if number % 7 == 0 {
            one.blocked_by(&[number - 1, number - 3])
        } else {
            one
        };
        let one = if number % 50 > 1 {
            one.sub_of(number - number % 50 + 1)
        } else {
            one
        };
        one.text("See #1 and `#2`.").labels(&["bug"])
    });
    let mut window = Window::with(as_sent(made.collect()), 120, 36);
    window.press("G ujk<Right><Enter>/19<Enter>");
    assert_eq!(window.chosen_rows().len(), 1);
}
