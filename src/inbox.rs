use super::*;
use crate::mailtm::{Letter, Provider};
use std::time::{Duration, Instant};

enum Task {
    Create,
    Check,
    Read(String, usize),
    Delete,
}
enum Update {
    Ready,
    Messages(Vec<Letter>),
    Imported(Box<Doc>, usize),
    Deleted,
}
type Reply = (Option<Box<dyn Provider>>, Result<Update, String>);

#[derive(Default)]
pub(super) struct Inbox {
    provider: Option<Box<dyn Provider>>,
    job: Option<mpsc::Receiver<Reply>>,
    address: String,
    rows: Vec<Letter>,
    next: Option<Instant>,
    last: Option<Instant>,
    error: Option<String>,
    action: &'static str,
    reading: bool,
    deleting: bool,
    stopping: bool,
    exiting: bool,
    failed_delete: bool,
    paused: bool,
}
fn run(mut provider: Option<Box<dyn Provider>>, task: Task) -> Reply {
    let result = (|| -> Result<Update, String> {
        if matches!(task, Task::Create) {
            provider = Some(mailtm::create()?);
            return Ok(Update::Ready);
        }
        let service = provider.as_mut().ok_or("No active mailbox.")?;
        match task {
            Task::Check => Ok(Update::Messages(service.list()?)),
            Task::Read(id, slot) => {
                let raw = service.source(&id)?;
                let mut doc = Doc::new(String::new(), import::parse(raw, true)?);
                doc.name = format!("Received · {}.eml", &doc.msg.hash[..8]);
                doc.eml = true;
                Ok(Update::Imported(Box::new(doc), slot))
            }
            Task::Delete => {
                service.delete()?;
                provider = None;
                Ok(Update::Deleted)
            }
            Task::Create => unreachable!(),
        }
    })();
    (provider, result)
}
impl Inbox {
    pub fn online(&self) -> bool {
        self.job.is_some() || self.provider.is_some()
    }
    pub fn label(&self) -> String {
        if self.online() {
            format!("Inbox  ({})", self.rows.len())
        } else {
            "Temporary inbox".into()
        }
    }
    pub fn status(&self) -> &'static str {
        if !self.online() {
            "Offline"
        } else if self.stopping {
            "Disconnecting"
        } else if self.paused {
            "Inbox paused"
        } else if self.error.is_some() {
            "Inbox error"
        } else {
            "Mail.tm"
        }
    }
    pub fn reading(&self) -> bool {
        self.job.is_some() && self.reading
    }
    fn start(&mut self, ctx: &Context, task: Task) {
        if self.job.is_some() {
            return;
        }
        self.reading = matches!(task, Task::Read(..));
        self.deleting = matches!(task, Task::Delete);
        self.action = match task {
            Task::Create => "Creating address…",
            Task::Read(..) => "Importing EML…",
            Task::Check => "Checking for mail…",
            Task::Delete => "Deleting mailbox…",
        };
        self.error = None;
        self.next = None;
        let provider = self.provider.take();
        let (tx, rx) = mpsc::channel();
        self.job = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let reply = run(provider, task);
            let _ = tx.send(reply);
            ctx.request_repaint();
        });
    }
    fn schedule(&mut self, seconds: u64) {
        self.next = Some(Instant::now() + Duration::from_secs(seconds))
    }
    fn poll(&mut self, ctx: &Context) -> Option<(Box<Doc>, usize)> {
        let mut imported = None;
        if let Some(rx) = &self.job {
            match rx.try_recv() {
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(250));
                    return None;
                }
                Err(_) => {
                    *self = Self::default();
                    self.error = Some(
                        "Inbox worker stopped. Remote deletion could not be confirmed.".into(),
                    );
                    self.stopping = false;
                    self.exiting = false;
                    self.address.clear();
                    self.rows.clear();
                }
                Ok((provider, result)) => {
                    self.job = None;
                    self.provider = provider;
                    match result {
                        Ok(Update::Ready) => {
                            self.address = self.provider.as_ref().unwrap().address().into();
                            self.schedule(0);
                        }
                        Ok(Update::Messages(rows)) => {
                            self.rows = rows;
                            self.last = Some(Instant::now());
                            self.schedule(10);
                        }
                        Ok(Update::Imported(doc, idx)) => {
                            if !self.stopping {
                                imported = Some((doc, idx));
                            }
                            self.schedule(10);
                        }
                        Ok(Update::Deleted) => {
                            let exiting = self.exiting;
                            *self = Self::default();
                            if exiting {
                                ctx.send_viewport_cmd(ViewportCommand::Close);
                            }
                        }
                        Err(e) => {
                            self.error = Some(e);
                            if self.deleting {
                                self.failed_delete = true;
                                self.stopping = false;
                                self.exiting = false;
                                self.paused = true;
                            } else if self.provider.is_some() {
                                self.schedule(60);
                            } else if self.exiting {
                                ctx.send_viewport_cmd(ViewportCommand::Close);
                            }
                        }
                    }
                }
            }
        }
        if self.stopping && self.provider.is_some() {
            self.start(ctx, Task::Delete)
        } else if !self.paused
            && let Some(next) = self.next
        {
            if next <= Instant::now() {
                self.start(ctx, Task::Check)
            } else {
                ctx.request_repaint_after(next.saturating_duration_since(Instant::now()));
            }
        }
        imported
    }
    pub(super) fn request_exit(&mut self, ctx: &Context) {
        self.exiting = true;
        self.stop(ctx)
    }
    fn stop(&mut self, ctx: &Context) {
        self.stopping = true;
        self.failed_delete = false;
        if self.job.is_none() {
            self.start(ctx, Task::Delete)
        }
    }
}
impl App {
    pub(super) fn inbox_events(&mut self, ctx: &Context) {
        if ctx.input(|i| i.viewport().close_requested()) && self.inbox.online() {
            if self.inbox.failed_delete
                && confirm(
                    "Leave mailbox on Mail.tm?",
                    "Deletion failed. Closing loses the temporary credentials. The mailbox may remain on Mail.tm. Exit anyway?",
                )
            {
                return;
            }
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.tab = Tab::Inbox;
            self.inbox.exiting = true;
            self.inbox.stop(ctx);
        }
        if let Some((doc, index)) = self.inbox.poll(ctx) {
            self.install_doc(index, *doc);
        }
        if self.inbox.exiting {
            self.tab = Tab::Inbox;
        }
    }
    pub(super) fn inbox_ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let inbox = &mut self.inbox;
        ui.add_space(5.);
        ui.horizontal(|ui| {
            ui.heading("Temporary inbox");
            ui.separator();
            ui.label("Provided by");
            ui.hyperlink_to("Mail.tm", "https://mail.tm/");
            if inbox.job.is_some() {
                ui.spinner();
                ui.label(inbox.action);
            }
        });
        ui.separator();
        if let Some(e) = &inbox.error {
            ui.colored_label(ui.visuals().error_fg_color, e);
            if inbox.failed_delete {
                ui.label("Deletion was not confirmed. Retry before leaving MailDeck.");
            }
        }
        if !inbox.online() {
            ui.set_max_width(690.);
            ui.add_space(18.);
            ui.label(strong("Test a delivered newsletter").size(17.));
            ui.add_space(6.);
            for (glyph, title, desc) in [
                (
                    "\u{e715}",
                    "Create an address",
                    "MailDeck creates a temporary Mail.tm inbox. No API key or personal account required.",
                ),
                (
                    "\u{e8c8}",
                    "Copy it into your test send",
                    "Use your newsletter platform’s Send test email command. Some platforms block disposable addresses.",
                ),
                (
                    "\u{e8ab}",
                    "Inspect or compare",
                    "MailDeck checks for new messages every 10 seconds. Choose Inspect A, then Compare as B for a second version.",
                ),
            ] {
                ui.horizontal_top(|ui| {
                    ui.label(icon(glyph).color(ui.visuals().hyperlink_color));
                    ui.add_space(5.);
                    ui.vertical(|ui| {
                        ui.label(strong(title));
                        ui.label(desc);
                    });
                });
                ui.add_space(9.);
            }
            ui.separator();
            ui.add_space(6.);
            ui.label(strong("Privacy"));
            ui.label("Mail.tm receives and stores messages sent to this address. Use non-sensitive test data only. Local newsletters stay on this PC and remote images are blocked by default.");
            small(
                ui,
                "MailDeck requests deletion when you delete the inbox or exit normally. A crash or network failure can leave the mailbox on Mail.tm.",
            );
            ui.add_space(12.);
            if ui
                .add(
                    Button::new(strong("Create temporary address").color(Color32::WHITE))
                        .fill(ACCENT)
                        .min_size(vec2(180., 30.)),
                )
                .clicked()
            {
                inbox.start(&ctx, Task::Create);
            }
            return;
        }
        if inbox.address.is_empty() {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(&inbox.address).monospace().size(16.));
            if ui.button("Copy address").clicked() {
                ctx.copy_text(inbox.address.clone());
                self.status = "Inbox address copied".into();
            }
            if ui.add_enabled(inbox.job.is_none() && !inbox.stopping && !inbox.failed_delete, Button::new("Refresh")).clicked() {
                inbox.start(&ctx, Task::Check)
            }
            if ui.add_enabled(!inbox.stopping && !inbox.failed_delete, Button::new(if inbox.paused { "Resume" } else { "Pause" })).clicked() {
                inbox.paused = !inbox.paused;
                if !inbox.paused {
                    inbox.schedule(0);
                }
            }
            if ui.add_enabled(!inbox.stopping, Button::new("Delete inbox…")).clicked() && confirm("Delete temporary inbox?", "Permanently delete this Mail.tm mailbox and all messages in it? Imported documents remain in MailDeck.") {
                inbox.stop(&ctx);
            }
        });
        if inbox.stopping {
            return;
        }
        if inbox.paused {
            small(
                ui,
                "Automatic checks paused. The mailbox can still receive email.",
            )
        } else if inbox.error.is_some() {
            small(ui, "Automatic retry in up to one minute.")
        } else {
            small(
                ui,
                "Checks every 10 seconds while MailDeck is open. Only download messages you recognize.",
            )
        }
        if let Some(last) = inbox.last {
            small(
                ui,
                format!("Last checked {} seconds ago", last.elapsed().as_secs()),
            );
            ctx.request_repaint_after(Duration::from_secs(1));
        }
        ui.separator();
        if inbox.rows.is_empty() {
            ui.add_space(12.);
            ui.label(strong("Waiting for a test email"));
            ui.label("Paste the address above into the recipient field of your test send.");
            return;
        }
        ui.label(strong(format!(
            "Received messages   ·   {} shown",
            inbox.rows.len()
        )));
        let mut choice = None;
        ScrollArea::vertical().show(ui, |ui| {
            for letter in &inbox.rows {
                ui.push_id(&letter.id, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.set_width((ui.available_width() - 260.).max(120.));
                            ui.add(Label::new(strong(&letter.subject)).truncate())
                                .on_hover_text(&letter.subject);
                            ui.add(
                                Label::new(
                                    RichText::new(format!(
                                        "{}    ·    {}    ·    {} bytes",
                                        letter.from, letter.date, letter.size
                                    ))
                                    .weak(),
                                )
                                .truncate(),
                            );
                        });
                        if letter.size > mailtm::MAX {
                            ui.label("Over 10 MiB");
                        } else {
                            ui.add_enabled_ui(
                                self.loading.is_none()
                                    && inbox.job.is_none()
                                    && !inbox.failed_delete,
                                |ui| {
                                    for (slot, label) in
                                        ["Inspect A", "Compare as B"].iter().enumerate()
                                    {
                                        if ui.button(*label).clicked() {
                                            choice = Some((letter.id.clone(), slot))
                                        }
                                    }
                                },
                            );
                        }
                    });
                    ui.separator();
                });
            }
        });
        if let Some((id, slot)) = choice {
            if self.docs.get(slot).is_some_and(|doc| {
                !doc.sample || doc.evidence.has_any() || !doc.reviewed.is_empty()
            }) && !confirm(
                "Replace newsletter?",
                "Replace this slot and discard its local screenshot and reviews?",
            ) {
                return;
            }
            inbox.start(&ctx, Task::Read(id, slot));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Fake(bool);
    impl Provider for Fake {
        fn address(&self) -> &str {
            "sample@example.invalid"
        }
        fn list(&mut self) -> Result<Vec<Letter>, &'static str> {
            Ok(vec![Letter {
                id: "m1".into(),
                subject: "Spring".into(),
                from: "Sender".into(),
                date: "Today".into(),
                size: 120,
            }])
        }
        fn source(&mut self, id: &str) -> Result<Vec<u8>, &'static str> {
            Ok(format!("Subject: Sample\r\nContent-Type: text/html; charset=utf-8\r\n\r\n<h1>{id}</h1><img src='https://example.invalid/pixel'>").into_bytes())
        }
        fn delete(&mut self) -> Result<(), &'static str> {
            if std::mem::take(&mut self.0) {
                Err("Temporary failure")
            } else {
                Ok(())
            }
        }
    }
    #[test]
    fn provider_to_inspector_and_comparison() {
        let mut app = App::default();
        assert!(!app.inbox.online());
        let (mut provider, list) = run(Some(Box::new(Fake(false))), Task::Check);
        assert!(matches!(list,Ok(Update::Messages(rows)) if rows.len()==1));
        for slot in 0..2 {
            let (p, reply) = run(provider, Task::Read(format!("message{slot}"), slot));
            provider = p;
            let Ok(Update::Imported(doc, idx)) = reply else {
                panic!("Missing message")
            };
            assert!(doc.eml && doc.path.is_none());
            assert!(doc.findings.iter().any(|f| f.id == "remote"));
            app.install_doc(idx, *doc);
        }
        assert!(app.tab == Tab::Variants);
        assert_ne!(app.docs[0].msg.hash, app.docs[1].msg.hash);
        assert!(app.recent.is_empty());
        assert!(!report::build(&app.docs, true).contains("example.invalid"));
    }
    #[test]
    fn failed_delete_can_be_retried() {
        let (provider, result) = run(Some(Box::new(Fake(true))), Task::Delete);
        assert!(result.is_err() && provider.is_some());
        let (provider, result) = run(provider, Task::Delete);
        assert!(matches!(result, Ok(Update::Deleted)) && provider.is_none());
    }
    #[test]
    fn pause_disables_due_poll() {
        let ctx = Context::default();
        let mut inbox = Inbox {
            provider: Some(Box::new(Fake(false))),
            paused: true,
            ..Default::default()
        };
        inbox.schedule(0);
        inbox.poll(&ctx);
        assert!(inbox.job.is_none());
        inbox.paused = false;
        inbox.poll(&ctx);
        assert!(inbox.job.is_some());
        for _ in 0..100 {
            inbox.poll(&ctx);
            if inbox.job.is_none() {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(inbox.rows.len(), 1);
        assert!(inbox.next.unwrap() > Instant::now());
    }
}
