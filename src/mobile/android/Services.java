private String action(String key) {
        switch (key) {
            // UBI_ACTIONS
            default: return null;
        }
    }
    private String pendingKey;
    private int generation;
    private void finishAction(int ticket, String result) {
        runOnUiThread(() -> {
            if (ticket != generation || pendingKey == null || screen == 0 || isDestroyed()) return;
            String key = pendingKey;
            pendingKey = null;
            if (nodes.has(key) && modal == null) dispatch(key, "Input", result);
        });
    }

    private void startAction(String key) {
        String op = action(key);
        if (op == null || screen == 0 || !nodes.has(key) || modal != null) return;
        if (pendingKey != null) {
            dispatch(key, "Input", "Another request is in progress.");
            return;
        }
        pendingKey = key;
        int ticket = ++generation;
        try {
            switch (op) {
                case "backup":
                case "restore":
                case "restoreAuto":
                    boolean writing = op.equals("backup");
                    byte[] saved = writing ? send(screen, "{\"tag\":\"Save\"}".getBytes(StandardCharsets.UTF_8)) : null;
                    if (writing && !new JSONObject(new String(saved,StandardCharsets.UTF_8)).has("state"))
                        throw new JSONException("Save failed");
                    String name = op.equals("restoreAuto") ? "auto:" + STATE_KEY : STATE_KEY;
                    new Thread(() -> snapshot(ticket, saved, name)).start();
                    break;
                case "camera":
                    startActivityForResult(new android.content.Intent(android.provider.MediaStore.ACTION_IMAGE_CAPTURE), 71);
                    break;
                case "notify":
                    if (android.os.Build.VERSION.SDK_INT >= 33 && checkSelfPermission("android.permission.POST_NOTIFICATIONS") != 0)
                        requestPermissions(new String[]{"android.permission.POST_NOTIFICATIONS"}, 72);
                    else notifyUser(ticket);
                    break;
                case "location":
                    if (checkSelfPermission("android.permission.ACCESS_COARSE_LOCATION") != 0)
                        requestPermissions(new String[]{"android.permission.ACCESS_COARSE_LOCATION"}, 73);
                    else locate(ticket);
                    break;
                default:
                    new Thread(() -> {
                        try { finishAction(ticket, fetch(op)); }
                        catch (Exception e) { finishAction(ticket, "Request failed. Check your connection and retry."); }
                    }).start();
            }
        } catch (Exception e) { finishAction(ticket, "Device action unavailable."); }
    }

    private String fetch(String url) throws Exception {
        javax.net.ssl.HttpsURLConnection c = (javax.net.ssl.HttpsURLConnection)new java.net.URL(url).openConnection();
        c.setInstanceFollowRedirects(false);
        c.setConnectTimeout(8000);
        c.setReadTimeout(8000);
        try {
            int status = c.getResponseCode();
            if (status < 200 || status >= 300) return "HTTP " + status;
            try (java.io.InputStream in = c.getInputStream()) {
                java.io.ByteArrayOutputStream body = new java.io.ByteArrayOutputStream();
                byte[] chunk = new byte[4096];
                for (int n; (n = in.read(chunk)) != -1;) {
                    if (body.size() + n > 16384) return "Response exceeds 16 KiB.";
                    body.write(chunk,0,n);
                }
                return body.toString("UTF-8");
            }
        } finally { c.disconnect(); }
    }

    private void snapshot(int ticket, byte[] data, String name) {
        try (android.database.sqlite.SQLiteDatabase db = openOrCreateDatabase("snapshots.db", MODE_PRIVATE, null)) {
            db.execSQL("CREATE TABLE IF NOT EXISTS snapshots (name TEXT PRIMARY KEY, model BLOB NOT NULL)");
            if (data != null) {
                db.execSQL("INSERT OR REPLACE INTO snapshots VALUES (?,?)", new Object[]{STATE_KEY,data});
                finishAction(ticket,"Local snapshot saved.");
                return;
            }
            db.beginTransactionNonExclusive();
            try (android.database.Cursor cursor = db.rawQuery("SELECT length(model) FROM snapshots WHERE name=?", new String[]{name})) {
                if (!cursor.moveToFirst()) { finishAction(ticket,"No saved snapshot."); return; }
                int size = cursor.getInt(0);
                if (size <= 0 || size > 4194304) throw new java.io.IOException();
                byte[] bytes = new byte[size];
                // Keep each read below the platform CursorWindow limit.
                for (int i = 0; i < size; i += 524288) {
                    try (android.database.Cursor part = db.rawQuery("SELECT substr(model,?,524288) FROM snapshots WHERE name=?", new String[]{Integer.toString(i+1),name})) {
                        if (!part.moveToFirst()) throw new java.io.IOException();
                        byte[] chunk = part.getBlob(0);
                        System.arraycopy(chunk,0,bytes,i,chunk.length);
                    }
                }
                runOnUiThread(() -> restoreSnapshot(ticket,bytes));
            } finally { db.endTransaction(); }
        } catch (Exception e) { finishAction(ticket,"Snapshot unavailable."); }
    }

    private void restoreSnapshot(int ticket, byte[] bytes) {
        if (ticket != generation || screen == 0 || pendingKey == null || !nodes.has(pendingKey) || modal != null) {
            finishAction(ticket,"Restore cancelled.");
            return;
        }
        long fresh = create();
        try {
            JSONObject candidate = new JSONObject(new String(send(fresh, bytes),StandardCharsets.UTF_8));
            if (!candidate.has("nodes") || !candidate.isNull("modal")) throw new JSONException("Invalid snapshot");
            destroy(screen);
            screen = fresh;
            fresh = 0;
            if (storage != null) storage.edit().putString(STATE_KEY,new String(bytes,StandardCharsets.UTF_8)).apply();
            dispatch(null,null,null);
            finishAction(ticket,"Snapshot restored.");
        } catch (JSONException e) { finishAction(ticket,"Snapshot incompatible."); }
        finally { if (fresh != 0) destroy(fresh); }
    }

    @Override public void onRequestPermissionsResult(int code,String[] permissions,int[] results) {
        super.onRequestPermissionsResult(code,permissions,results);
        if (pendingKey == null) return;
        if (results.length == 0 || results[0] != 0) { finishAction(generation,"Permission denied."); return; }
        try {
            if (code == 72) notifyUser(generation);
            if (code == 73) locate(generation);
        } catch (RuntimeException e) { finishAction(generation,"Device action unavailable."); }
    }

    private void notifyUser(int ticket) {
        android.app.NotificationManager manager = getSystemService(android.app.NotificationManager.class);
        if (!manager.areNotificationsEnabled()) { finishAction(ticket,"Notifications disabled."); return; }
        android.app.Notification.Builder builder;
        if (android.os.Build.VERSION.SDK_INT >= 26) {
            manager.createNotificationChannel(new android.app.NotificationChannel("ubi","Updates",3));
            builder = new android.app.Notification.Builder(this,"ubi");
        } else builder = new android.app.Notification.Builder(this);
        manager.notify(1,builder.setContentTitle("Ubi").setContentText("Notifications are enabled.")
            .setSmallIcon(android.R.drawable.ic_dialog_info).setAutoCancel(true).build());
        finishAction(ticket,"Notification sent.");
    }

    private void locate(int ticket) {
        android.location.LocationManager manager = getSystemService(android.location.LocationManager.class);
        android.location.LocationListener listener = new android.location.LocationListener() {
            public void onLocationChanged(android.location.Location l) {
                finishAction(ticket, String.format(java.util.Locale.ROOT,"Approximate: %.2f, %.2f",l.getLatitude(),l.getLongitude()));
            }
            public void onProviderEnabled(String s) {}
            public void onProviderDisabled(String s) { finishAction(ticket,"Location disabled."); }
            public void onStatusChanged(String s,int i,Bundle b) {}
        };
        manager.requestSingleUpdate(android.location.LocationManager.NETWORK_PROVIDER,listener,getMainLooper());
        scroll.postDelayed(() -> {
            manager.removeUpdates(listener);
            finishAction(ticket,"Location unavailable.");
        },12000);
    }

    @Override protected void onActivityResult(int code,int result,android.content.Intent data) {
        super.onActivityResult(code,result,data);
        if (code != 71 || pendingKey == null) return;
        android.graphics.Bitmap photo = result == RESULT_OK && data != null ? data.getParcelableExtra("data") : null;
        if (photo == null) { finishAction(generation,"Camera cancelled."); return; }
        try (java.io.OutputStream out = openFileOutput("capture.jpg",MODE_PRIVATE)) {
            finishAction(generation,photo.compress(android.graphics.Bitmap.CompressFormat.JPEG,90,out)
                ? "Photo preview saved privately." : "Photo could not be saved.");
        } catch (java.io.IOException e) { finishAction(generation,"Photo could not be saved."); }
    }
