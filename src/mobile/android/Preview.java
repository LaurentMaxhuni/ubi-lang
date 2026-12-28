    private final java.util.concurrent.ExecutorService io = java.util.concurrent.Executors.newSingleThreadExecutor();
    private final android.os.Handler main = new android.os.Handler(android.os.Looper.getMainLooper());
    private final Runnable poll = () -> dispatch(null, null, null);
    private long revision;
    private boolean stopped;

    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        scroll = new ScrollView(this);
        scroll.setFillViewport(true);
        scroll.setOnApplyWindowInsetsListener((v, i) -> {
            v.setPadding(i.getSystemWindowInsetLeft(), i.getSystemWindowInsetTop(),
                i.getSystemWindowInsetRight(), i.getSystemWindowInsetBottom());
            return i;
        });
        setContentView(scroll);
        poll.run();
    }

    @Override public void onDestroy() {
        stopped = true;
        main.removeCallbacks(poll);
        io.shutdownNow();
        if (dialog != null) dialog.dismiss();
        if (removeBack != null) removeBack.run();
        super.onDestroy();
    }

    private void dispatch(String key, String tag, Object value) {
        if (binding || stopped) return;
        main.removeCallbacks(poll);
        final long version = revision;
        io.execute(() -> {
            java.net.HttpURLConnection c = null;
            try {
                JSONObject request = new JSONObject().put("revision", version);
                if (key != null) request.put("event", new JSONObject().put("key",key).put("tag",tag).put("value",value));
                c = (java.net.HttpURLConnection)new java.net.URL("__URL__").openConnection(java.net.Proxy.NO_PROXY);
                c.setConnectTimeout(1500);
                c.setReadTimeout(4000);
                c.setInstanceFollowRedirects(false);
                c.setRequestProperty("X-Ubi-Preview", "__SESSION__");
                c.setDoOutput(true);
                byte[] body = request.toString().getBytes(StandardCharsets.UTF_8);
                c.setFixedLengthStreamingMode(body.length);
                try (java.io.OutputStream out = c.getOutputStream()) { out.write(body); }
                if (c.getResponseCode() == 204) return;
                try (java.io.InputStream in = c.getInputStream()) {
                    java.io.ByteArrayOutputStream bytes = new java.io.ByteArrayOutputStream();
                    byte[] chunk = new byte[8192];
                    int n;
                    while ((n = in.read(chunk)) != -1) {
                        if (bytes.size() + n > 5 * 1024 * 1024) throw new java.io.IOException("Screen too large");
                        bytes.write(chunk,0,n);
                    }
                    JSONObject response = new JSONObject(bytes.toString("UTF-8"));
                    main.post(() -> receive(response));
                }
            } catch (Exception e) {
                main.post(() -> { if (!stopped && revision == 0 && scroll.getChildCount() == 0) {
                    TextView label = new TextView(this);
                    label.setText("Waiting for Ubi preview…");
                    scroll.addView(label);
                }});
            } finally {
                if (c != null) c.disconnect();
                main.post(() -> { if (!stopped) { main.removeCallbacks(poll); main.postDelayed(poll, 350); } });
            }
        });
    }

    private void receive(JSONObject response) {
        if (stopped) return;
        binding = true;
        try {
            if (response.has("error")) throw new JSONException(response.getString("error"));
            revision = response.getLong("revision");
            JSONObject result = response.getJSONObject("screen");
