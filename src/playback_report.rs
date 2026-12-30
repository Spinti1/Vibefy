//! Session-only playback measurements. Do not retain track, account or device identifiers.
//! Each task records only its own foreground request; speculative tasks are not inherited.
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::Instant,
};

const LIMIT: usize = 7;
static RECENT: Mutex<VecDeque<Attempt>> = Mutex::new(VecDeque::new());
tokio::task_local! { static CURRENT: Attempt; }

#[derive(Clone)]
pub(crate) struct Attempt(Arc<Mutex<Sample>>);

#[derive(Clone, Copy, Debug)]
pub(crate) enum Event {
    Lookup,
    FullSearch,
    Fetch,
    Bytes,
    Cache,
    Offline,
    Prefetch,
    Retry,
    Ready,
    Failed,
    Interrupted,
    Timeout,
    MissingHelper,
    MissingMetadata,
    Cancelled,
    Source(&'static str),
}

#[derive(Clone)]
struct Sample {
    start: Instant,
    imported: bool,
    state: &'static str,
    elapsed: u32,
    lookup: Option<u32>,
    bytes: Option<u32>,
    requests: u16,
    retries: u16,
    failures: u16,
    last_error: &'static str,
    path: &'static str,
}

impl Sample {
    fn record(&mut self, event: Event) {
        use Event::*;
        let ms = self.start.elapsed().as_millis().min(999_999) as u32;
        self.elapsed = ms;
        match event {
            Lookup => self.lookup = Some(ms),
            FullSearch => self.path = "full",
            Fetch => {
                self.requests = self.requests.saturating_add(1);
                if self.path == "-" {
                    self.path = "network";
                }
            }
            Bytes => {
                self.bytes.get_or_insert(ms);
            }
            Offline => self.path = "offline",
            Cache => self.path = "cache",
            Prefetch => self.path = "prefetch",
            Retry => self.retries = self.retries.saturating_add(1),
            Ready => self.state = "ready",
            Failed if self.state == "timeout" => return,
            Failed => self.state = "failed",
            Interrupted => self.state = "interrupted",
            Timeout => self.state = "timeout",
            MissingHelper => self.state = "no-helper",
            MissingMetadata => self.state = "no-metadata",
            Cancelled => self.state = "cancelled",
            Source(code) => {
                self.failures = self.failures.saturating_add(1);
                self.last_error = match code {
                    "http-403" | "http-404" | "http-429" | "http-5xx" | "dns" | "tls"
                    | "timeout" | "reset" | "refused" | "format" | "access" => code,
                    _ => "other",
                };
            }
        }
    }
}

impl Attempt {
    fn new(imported: bool) -> Self {
        Self(Arc::new(Mutex::new(Sample {
            start: Instant::now(),
            imported,
            state: "loading",
            elapsed: 0,
            lookup: None,
            bytes: None,
            requests: 0,
            retries: 0,
            failures: 0,
            last_error: "-",
            path: "-",
        })))
    }
    pub(crate) fn begin(imported: bool) -> Self {
        let attempt = Self::new(imported);
        if let Ok(mut recent) = RECENT.lock() {
            if recent.len() >= LIMIT {
                recent.pop_front();
            }
            recent.push_back(attempt.clone());
        }
        attempt
    }
    pub(crate) fn mark(&self, event: Event) {
        if let Ok(mut sample) = self.0.lock() {
            sample.record(event);
        }
    }
    // The resolver holds large I/O buffers. Keep it off the caller's stack
    // when the watchdog races it against prefetch and cancellation.
    pub(crate) fn observe<F: std::future::Future>(
        &self,
        future: F,
    ) -> impl std::future::Future<Output = F::Output> {
        CURRENT.scope(self.clone(), Box::pin(future))
    }
}

pub(crate) fn mark(event: Event) {
    let _ = CURRENT.try_with(|attempt| attempt.mark(event));
}

pub(crate) fn clear() {
    if let Ok(mut recent) = RECENT.lock() {
        recent.clear();
    }
}

#[derive(Clone)]
pub(crate) struct Report(String);
impl Report {
    pub(crate) fn snapshot() -> Option<Self> {
        let recent = RECENT.lock().ok()?.clone();
        Self::render(&recent)
    }
    fn render(recent: &VecDeque<Attempt>) -> Option<Self> {
        use std::fmt::Write;
        if recent.is_empty() {
            return None;
        }
        let mut text = format!(
            "Vibefy {} / {} / newest first\n",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS
        );
        text.push_str("ms from Play: lookup / first bytes / ready or last event\n");
        let time = |ms: Option<u32>| ms.map_or_else(|| "-".into(), |n| n.to_string());
        for attempt in recent.iter().rev().take(LIMIT) {
            let s = attempt.0.lock().ok()?.clone();
            let kind = if s.imported { "import" } else { "track" };
            let elapsed = if s.state == "loading" {
                s.start.elapsed().as_millis().min(999_999) as u32
            } else {
                s.elapsed
            };
            writeln!(
                text,
                "{kind} {} {} | {}/{}/{} | fetch={} retry={} errors={} {}",
                s.path,
                s.state,
                time(s.lookup),
                time(s.bytes),
                elapsed,
                s.requests,
                s.retries,
                s.failures,
                s.last_error
            )
            .ok()?;
        }
        Some(Self(text))
    }
    pub(crate) fn text(&self) -> &str {
        &self.0
    }
    pub(crate) fn github_url(&self) -> String {
        format!(
            "https://github.com/Spinti1/Vibefy/issues/new?title=Playback%20diagnostics%20{}&body={}",
            env!("CARGO_PKG_VERSION"),
            urlencoding::encode(&format!("```text\n{}```", self.0))
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn report_is_bounded_and_only_contains_safe_values() {
        let mut samples = VecDeque::new();
        assert!(Report::render(&samples).is_none());
        for _ in 0..10 {
            let a = Attempt::new(true);
            a.mark(Event::Source("private@example.com?token=SKIP"));
            a.mark(Event::Interrupted);
            samples.push_back(a);
        }
        let r = Report::render(&samples).unwrap();
        assert_eq!(r.text().matches("interrupted").count(), LIMIT);
        assert!(!r.text().contains("private"));
        let url = r.github_url();
        assert!(url.len() < 1900);
        let body = urlencoding::decode(url.split_once("&body=").unwrap().1).unwrap();
        assert_eq!(body, format!("```text\n{}```", r.text()));
    }
    #[test]
    fn fixed_error_codes_and_retry_timing_fit_the_issue_url() {
        let a = Attempt::new(true);
        a.mark(Event::Source("http-429"));
        a.mark(Event::Timeout);
        a.mark(Event::Failed);
        {
            let mut s = a.0.lock().unwrap();
            assert_eq!(s.state, "timeout");
            assert_eq!(s.last_error, "http-429");
            s.elapsed = 999999;
            s.lookup = Some(999999);
            s.bytes = Some(999999);
            s.requests = u16::MAX;
            s.retries = u16::MAX;
            s.failures = u16::MAX;
            s.path = "prefetch";
            s.state = "interrupted";
        }
        let samples = VecDeque::from(vec![a; LIMIT]);
        let report = Report::render(&samples).unwrap();
        assert!(report.github_url().len() < 1900);
    }

    #[tokio::test]
    async fn concurrent_reports_are_isolated_and_snapshots_do_not_change() {
        let a = Attempt::new(true);
        let b = Attempt::new(false);
        tokio::join!(
            a.observe(async {
                mark(Event::Fetch);
                tokio::task::yield_now().await;
                mark(Event::Source("http-403"));
                mark(Event::Retry);
            }),
            b.observe(async {
                mark(Event::Cache);
                mark(Event::Ready);
            })
        );
        let samples = VecDeque::from([a.clone(), b]);
        let r = Report::render(&samples).unwrap();
        a.mark(Event::Ready);
        assert!(
            r.text()
                .lines()
                .nth(2)
                .unwrap()
                .contains("track cache ready")
        );
        assert!(r.text().ends_with("fetch=1 retry=1 errors=1 http-403\n"));
        assert!(r.text().contains("import network loading"));
    }
}
