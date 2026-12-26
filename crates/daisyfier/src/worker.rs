//! Achtergrondthread voor analyse en conversie.
//!
//! De worker is volledig Qt-vrij en communiceert via een commando-kanaal en een
//! gedeelde gebeurtenissenwachtrij. De Qt-hoofdthread pollt die wachtrij vanuit
//! QML (`pollEvents`), waardoor alle eigenschappen veilig op de GUI-thread
//! worden bijgewerkt.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;

use daisyfier_core::{
    plan_book_with_progress, write_book, BookPlan, CancelToken, ExistingOutputPolicy,
    PlanOptions, ProgressEvent, Tools, WriteResult,
};

pub enum WorkerCommand {
    Analyze {
        job_id: u64,
        paths: Vec<PathBuf>,
        options: PlanOptions,
        tools: Tools,
        cancel: CancelToken,
    },
    Convert {
        job_id: u64,
        plan: BookPlan,
        policy: ExistingOutputPolicy,
        tools: Tools,
        cancel: CancelToken,
    },
}

pub enum WorkerEvent {
    AnalysisProgress {
        job_id: u64,
        event: ProgressEvent,
    },
    AnalysisFinished {
        job_id: u64,
        plan: BookPlan,
    },
    AnalysisFailed {
        job_id: u64,
        message: String,
        cancelled: bool,
    },
    ConversionProgress {
        job_id: u64,
        event: ProgressEvent,
    },
    ConversionFinished {
        job_id: u64,
        result: WriteResult,
    },
    ConversionFailed {
        job_id: u64,
        message: String,
        cancelled: bool,
    },
}

pub struct Worker {
    tx: Sender<WorkerCommand>,
    events: Arc<Mutex<VecDeque<WorkerEvent>>>,
}

impl Worker {
    pub fn spawn() -> Self {
        let (tx, rx) = mpsc::channel::<WorkerCommand>();
        let events: Arc<Mutex<VecDeque<WorkerEvent>>> = Arc::new(Mutex::new(VecDeque::new()));
        let worker_events = events.clone();
        let _ = thread::Builder::new()
            .name("daisyfier-worker".to_string())
            .spawn(move || worker_loop(rx, worker_events));
        Worker { tx, events }
    }

    pub fn send(&self, command: WorkerCommand) -> bool {
        self.tx.send(command).is_ok()
    }

    pub fn drain_events(&self) -> Vec<WorkerEvent> {
        let mut guard = match self.events.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.drain(..).collect()
    }
}

fn worker_loop(rx: Receiver<WorkerCommand>, events: Arc<Mutex<VecDeque<WorkerEvent>>>) {
    while let Ok(command) = rx.recv() {
        match command {
            WorkerCommand::Analyze {
                job_id,
                paths,
                options,
                tools,
                cancel,
            } => {
                let push_events = events.clone();
                let result = plan_book_with_progress(
                    &paths,
                    &options,
                    &tools,
                    &|event| {
                        push_event(
                            &push_events,
                            WorkerEvent::AnalysisProgress { job_id, event },
                        );
                    },
                    &cancel,
                );
                match result {
                    Ok(plan) => push_event(&events, WorkerEvent::AnalysisFinished { job_id, plan }),
                    Err(err) => {
                        let cancelled = err.is_cancelled() || cancel.is_cancelled();
                        push_event(
                            &events,
                            WorkerEvent::AnalysisFailed {
                                job_id,
                                message: err.to_string(),
                                cancelled,
                            },
                        );
                    }
                }
            }
            WorkerCommand::Convert {
                job_id,
                plan,
                policy,
                tools,
                cancel,
            } => {
                let push_events = events.clone();
                let result = write_book(
                    &plan,
                    &tools,
                    policy,
                    &|event| {
                        push_event(
                            &push_events,
                            WorkerEvent::ConversionProgress { job_id, event },
                        );
                    },
                    &cancel,
                );
                match result {
                    Ok(result) => {
                        push_event(&events, WorkerEvent::ConversionFinished { job_id, result })
                    }
                    Err(err) => {
                        let cancelled = err.is_cancelled() || cancel.is_cancelled();
                        push_event(
                            &events,
                            WorkerEvent::ConversionFailed {
                                job_id,
                                message: err.to_string(),
                                cancelled,
                            },
                        );
                    }
                }
            }
        }
    }
}

fn push_event(events: &Arc<Mutex<VecDeque<WorkerEvent>>>, event: WorkerEvent) {
    let mut guard = match events.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    guard.push_back(event);
    // Houd de wachtrij begrensd als de GUI even niet pollt.
    while guard.len() > 4096 {
        guard.pop_front();
    }
}
