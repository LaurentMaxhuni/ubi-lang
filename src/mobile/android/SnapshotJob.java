public static final class SnapshotJob extends android.app.job.JobService {
        static void schedule(android.content.Context context) {
            android.app.job.JobScheduler scheduler = context.getSystemService(android.app.job.JobScheduler.class);
            if (scheduler.getPendingJob(7811) == null) {
                scheduler.schedule(new android.app.job.JobInfo.Builder(7811,
                    new android.content.ComponentName(context, SnapshotJob.class))
                    .setPeriodic(6 * 60 * 60 * 1000L).build());
            }
        }

        private volatile android.app.job.JobParameters active;
        @Override public boolean onStartJob(android.app.job.JobParameters params) {
            active = params;
            new Thread(() -> {
                boolean retry = false;
                try {
                    String saved = getSharedPreferences("ubi-state", MODE_PRIVATE).getString(STATE_KEY, null);
                    if (saved != null && active == params) {
                        byte[] data = saved.getBytes(StandardCharsets.UTF_8);
                        if (data.length <= 4194304 && new JSONObject(saved).has("state")) {
                            try (android.database.sqlite.SQLiteDatabase db = openOrCreateDatabase("snapshots.db", MODE_PRIVATE, null)) {
                                db.execSQL("CREATE TABLE IF NOT EXISTS snapshots (name TEXT PRIMARY KEY, model BLOB NOT NULL)");
                                if (active == params) db.execSQL("INSERT OR REPLACE INTO snapshots VALUES (?,?)",
                                    new Object[]{"auto:" + STATE_KEY, data});
                            }
                        }
                    }
                } catch (Exception e) { retry = true; }
                final boolean reschedule = retry;
                new android.os.Handler(getMainLooper()).post(() -> {
                    if (active == params) {
                        active = null;
                        jobFinished(params, reschedule);
                    }
                });
            }).start();
            return true;
        }
        @Override public boolean onStopJob(android.app.job.JobParameters params) {
            active = null;
            return true;
        }
    }
