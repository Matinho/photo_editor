//! One worker thread: one photo at a time, since the models need a lot of memory.

use std::collections::HashMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use photo_editor_core::{
    EditJob, Inpainter, JobRunner, JobState, Kind, PhotoStore, Segmenter, SizeCatalog,
};
use photo_editor_imaging::{encode_mask, encode_photo, load_rgb, run, EditError, Format};

const CRASHED: &str = "no se pudo completar la edición";

#[derive(Default)]
struct States(Mutex<HashMap<String, JobState>>);

impl States {
    fn lock(&self) -> MutexGuard<'_, HashMap<String, JobState>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub struct ThreadRunner {
    states: Arc<States>,
    queue: Sender<(String, EditJob)>,
}

impl ThreadRunner {
    pub fn new(
        store: Arc<dyn PhotoStore>,
        catalog: Arc<SizeCatalog>,
        mut segmenter: impl Segmenter + Send + 'static,
        mut inpainter: impl Inpainter + Send + 'static,
    ) -> Self {
        let states = Arc::new(States::default());
        let shared = Arc::clone(&states);
        let (queue, jobs) = channel::<(String, EditJob)>();
        thread::spawn(move || {
            for (id, job) in jobs {
                shared.lock().insert(id.clone(), JobState::Running);
                let state = catch_unwind(AssertUnwindSafe(|| {
                    edit(&*store, &catalog, &job, &mut segmenter, &mut inpainter)
                }))
                .unwrap_or_else(|_| Err(CRASHED.to_owned()))
                .unwrap_or_else(JobState::Failed);
                shared.lock().insert(id, state);
            }
        });
        Self { states, queue }
    }
}

impl JobRunner for ThreadRunner {
    fn submit(&self, job: EditJob) -> String {
        let mut states = self.states.lock();
        let id = (states.len() + 1).to_string();
        states.insert(id.clone(), JobState::Queued);
        if self.queue.send((id.clone(), job)).is_err() {
            states.insert(id.clone(), JobState::Failed(CRASHED.to_owned()));
        }
        id
    }

    fn state(&self, id: &str) -> Option<JobState> {
        self.states.lock().get(id).cloned()
    }
}

fn edit(
    store: &dyn PhotoStore,
    catalog: &SizeCatalog,
    job: &EditJob,
    segmenter: &mut dyn Segmenter,
    inpainter: &mut dyn Inpainter,
) -> Result<JobState, String> {
    let frame = catalog
        .resolve(&job.recipe.size)
        .map_err(|_| "ese tamaño no existe".to_owned())?;
    let path = store.path(&job.photo).map_err(|_| CRASHED.to_owned())?;
    let (image, icc) = load_rgb(&path).map_err(|_| "no se pudo abrir la foto".to_owned())?;
    let edited = run(image, &job.recipe, frame, segmenter, inpainter).map_err(message)?;

    let keep = |bytes: Vec<u8>| {
        store.add(&bytes, Kind::Png).map_err(|e| {
            eprintln!("cannot keep a result: {e}");
            CRASHED.to_owned()
        })
    };
    let result = keep(encode_photo(&edited, Format::Png, icc)?)?;
    let mask = encode_mask(&edited)?.map(keep).transpose()?;
    Ok(JobState::Done {
        result,
        mask,
        cuts_people: edited.cuts_people,
    })
}

fn message(error: EditError) -> String {
    match error {
        EditError::NoPeople => {
            "no se encontraron personas en la foto; márcalas con Persona o usa el modo Sin recortar"
                .to_owned()
        }
        EditError::Recipe(e) => format!("opciones no válidas: {e}"),
        EditError::Size => "con esa foto y ese tamaño no queda nada para imprimir".to_owned(),
        // names what is missing: the model folder, the runtime or the model file
        EditError::Model(e) => {
            eprintln!("model failed: {e}");
            format!("no se pudo usar el modelo: {e}")
        }
    }
}
