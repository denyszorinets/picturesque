//! Building the [`Api`]: services wired to the infrastructure of an
//! [`AppContext`].

use super::*;

impl Api {
    /// Builds the use cases; nothing runs until
    /// [`start_background_work`](Self::start_background_work).
    pub fn new(ctx: AppContext) -> Result<Self, ApiError> {
        let decoder = Arc::clone(&ctx.decoder);
        let thumbnails = Arc::new(ThumbnailService::new(
            Arc::clone(&ctx.catalog),
            Arc::clone(&ctx.settings_store),
            Arc::clone(&ctx.fs),
            ctx.decoder,
            ctx.cache_dir,
        ));
        let events = Arc::new(EventHooks::new(ctx.events));
        let models = Arc::new(ModelService::new(
            ctx.models,
            ctx.model_store,
            Arc::clone(&events) as Arc<dyn EventSink>,
        ));
        // AI analyzers join once their models are downloaded.
        let mut analyzers = ctx.analyzers;
        analyzers.push(Arc::new(ClipAnalyzer::new(
            Arc::clone(&models),
            Arc::clone(&ctx.inference),
            Arc::clone(&ctx.settings_store),
        )));
        analyzers.push(Arc::new(FaceAnalyzer::new(
            Arc::clone(&models),
            Arc::clone(&ctx.inference),
            Arc::clone(&ctx.settings_store),
        )));
        analyzers.push(Arc::new(PoseAnalyzer::new(
            Arc::clone(&models),
            Arc::clone(&ctx.inference),
            Arc::clone(&ctx.settings_store),
        )));
        let export = Arc::new(ExportService::new(
            Arc::clone(&ctx.catalog),
            Arc::clone(&ctx.fs),
            decoder,
            Arc::clone(&ctx.pixels),
            Arc::clone(&ctx.settings_store),
            Arc::clone(&events) as Arc<dyn EventSink>,
            Arc::clone(&ctx.sidecars),
        ));
        let analysis = Arc::new(AnalysisService::new(
            Arc::clone(&ctx.catalog),
            Arc::clone(&thumbnails),
            ctx.pixels,
            analyzers,
            Arc::clone(&events) as Arc<dyn EventSink>,
        ));
        let _ = events.analysis.set(Arc::clone(&analysis));
        let series = Arc::new(SeriesService::new(
            Arc::clone(&ctx.catalog),
            Arc::clone(&ctx.settings_store),
            Arc::clone(&events) as Arc<dyn EventSink>,
        ));
        let _ = events.series.set(Arc::clone(&series));
        let people = Arc::new(PeopleService::new(
            Arc::clone(&ctx.people_store),
            Arc::clone(&ctx.catalog),
        ));
        let _ = events.people.set(Arc::clone(&people));
        let embeddings = Arc::new(EmbeddingIndex::new(Arc::clone(&ctx.catalog)));
        let _ = events.embeddings.set(Arc::clone(&embeddings));
        let pipeline = Arc::new(ImportPipeline::new(PipelineDeps {
            store: Arc::clone(&ctx.pipeline_store),
            catalog: Arc::clone(&ctx.catalog),
            settings: Arc::clone(&ctx.settings_store),
            fs: Arc::clone(&ctx.fs),
            metadata: Arc::clone(&ctx.metadata),
            geocoder: Arc::clone(&ctx.geocoder),
            sidecars: Arc::clone(&ctx.sidecars),
            events: Arc::clone(&events) as Arc<dyn EventSink>,
            watcher: Arc::clone(&ctx.watcher),
        }));
        {
            // Each imported photo gets its thumbnail, analysis and series.
            let (thumbnails, analysis, series) = (
                Arc::clone(&thumbnails),
                Arc::clone(&analysis),
                Arc::clone(&series),
            );
            pipeline.on_imported(move || {
                thumbnails.prefill_in_background();
                analysis.wake();
                series.notify();
            });
        }
        let originals = Arc::new(crate::originals::OriginalsService::new(
            Arc::clone(&ctx.pipeline_store),
            Arc::clone(&ctx.catalog),
            Arc::clone(&ctx.fs),
            Arc::clone(&ctx.settings_store),
            Arc::clone(&events) as Arc<dyn EventSink>,
        ));
        {
            let originals = Arc::clone(&originals);
            pipeline.after_import(move |job_id| originals.after_import(job_id));
        }
        let catalog = Arc::clone(&ctx.catalog);
        let sidecars = Arc::new(SidecarService::new(
            Arc::clone(&ctx.catalog),
            Arc::clone(&ctx.settings_store),
            Arc::clone(&ctx.sidecars),
            Arc::clone(&events) as Arc<dyn EventSink>,
        ));
        let search = Arc::new(TextSearch::new(
            Arc::clone(&models),
            Arc::clone(&ctx.inference),
            Arc::clone(&ctx.settings_store),
            Arc::clone(&embeddings),
        ));
        series.set_text_encoder(Arc::clone(&search));
        let rejects = RejectsService::new(
            Arc::clone(&catalog),
            Arc::clone(&ctx.fs),
            Arc::clone(&ctx.settings_store),
        );
        let reject_delete = Arc::new(crate::reject_delete::RejectDeleteService::new(
            Arc::clone(&catalog),
            Arc::clone(&ctx.fs),
            Arc::clone(&ctx.settings_store),
            Arc::clone(&events) as Arc<dyn EventSink>,
            Arc::clone(&thumbnails),
            Arc::clone(&series),
            rejects.running_lock(),
        ));
        let critic = Arc::new(crate::critic::CritiqueService::new(
            Arc::clone(&catalog),
            Arc::clone(&ctx.settings_store),
            Arc::clone(&thumbnails),
            Arc::clone(&models),
            ctx.critic,
        ));
        let activity = Arc::new(crate::critic::background::Activity::default());
        let background_critic = Arc::new(crate::critic::background::BackgroundCritic::new(
            crate::critic::background::BackgroundDeps {
                critiques: Arc::clone(&critic),
                catalog: Arc::clone(&catalog),
                settings: Arc::clone(&ctx.settings_store),
                series: Arc::clone(&series),
                analysis: Arc::clone(&analysis),
                pipeline: Arc::clone(&pipeline),
                power: ctx.power,
                activity: Arc::clone(&activity),
                events: Arc::clone(&events) as Arc<dyn EventSink>,
            },
        ));
        Ok(Self {
            critic,
            background_critic,
            activity,
            originals,
            clear: crate::clear::ClearService::new(
                Arc::clone(&catalog),
                Arc::clone(&ctx.fs),
                Arc::clone(&ctx.settings_store),
            ),
            finish: crate::finish::FinishService::new(Arc::clone(&catalog), Arc::clone(&sidecars)),
            pipeline,
            export,
            search,
            rejects,
            reject_delete,
            ai: AiService::new(ctx.inference, Arc::clone(&ctx.settings_store)),
            settings: SettingsService::new(ctx.settings_store, ctx.fs, Arc::clone(&catalog)),
            thumbnails,
            catalog,
            sidecars,
            analysis,
            series,
            people,
            models,
            embeddings,
        })
    }
}

/// Half the cores (at least one), leaving the rest for the UI and imports.
pub(super) fn analysis_workers() -> usize {
    std::thread::available_parallelism().map_or(1, |n| (n.get() / 2).max(1))
}
