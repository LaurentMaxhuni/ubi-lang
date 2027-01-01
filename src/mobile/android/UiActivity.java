package dev.ubi.app;

import android.app.Activity;
import android.app.Dialog;
import android.content.SharedPreferences;
import android.content.res.ColorStateList;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.os.Bundle;
import android.text.*;
import android.view.*;
import android.widget.*;
import java.nio.charset.StandardCharsets;
import org.json.*;

public final class MainActivity extends Activity {
    // Ubi packaged host begin
    static { System.loadLibrary("ubi"); }
    private static native long create();
    private static native byte[] send(long screen, byte[] event);
    private static native void destroy(long screen);
    private long screen;
    // Ubi packaged host end
    private boolean binding;
    private ScrollView scroll;
    private JSONObject nodes;
    private int ink, surface, accent, line;
    // Ubi packaged host begin
    private static final String STATE_KEY = "__UBI_STATE_KEY__";
    private SharedPreferences storage;
    // Ubi packaged host end
    private String restore, modal, route, back;
    private Dialog dialog;
    private ScrollView modalBody;
    private Runnable removeBack;

    // Ubi packaged host begin
    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        Object retained = getLastNonConfigurationInstance();
        screen = retained instanceof Long ? (Long)retained : create();
        if (!STATE_KEY.isEmpty()) {
            storage = getSharedPreferences("ubi-state", MODE_PRIVATE);
            if (retained == null) restore = storage.getString(STATE_KEY, null);
        }
        scroll = new ScrollView(this);
        scroll.setFillViewport(true);
        scroll.setOnApplyWindowInsetsListener((v, i) -> {
            v.setPadding(i.getSystemWindowInsetLeft(), i.getSystemWindowInsetTop(),
                i.getSystemWindowInsetRight(), i.getSystemWindowInsetBottom());
            return i;
        });
        setContentView(scroll);
        dispatch(null, null, null);
        if (state == null) openRoute(getIntent().getData());
    }

    private String routeKey(String path) {
        switch (path) {
            // UBI_ROUTES
            default: return null;
        }
    }

    private void openRoute(android.net.Uri uri) {
        if (uri == null || !"__UBI_SCHEME__".equals(uri.getScheme()) || !"open".equals(uri.getAuthority())
            || nodes == null || modal != null) return;
        java.util.List<String> path = uri.getPathSegments();
        if (path.size() != 1 && path.size() != 2) return;
        String key = routeKey(path.get(0));
        JSONObject tab = key == null ? null : nodes.optJSONObject(key);
        if (tab == null || !"Tab".equals(tab.optString("kind")) || tab.optBoolean("disabled")) return;
        dispatch(key, "Select", null);
        if (path.size() == 2 && key.equals(route)) dispatch(key, "Route", path.get(1));
    }

    @Override protected void onNewIntent(android.content.Intent intent) {
        super.onNewIntent(intent);
        openRoute(intent.getData());
    }

    // UBI_SERVICES

    @Override public Object onRetainNonConfigurationInstance() { return screen; }
    @Override public void onDestroy() {
        if (dialog != null) dialog.dismiss();
        if (removeBack != null) removeBack.run();
        if (!isChangingConfigurations()) destroy(screen);
        screen = 0;
        super.onDestroy();
    }
    // Ubi packaged host end

    @Override public void onBackPressed() {
        if (back != null) dispatch(back, "Select", null);
        else super.onBackPressed();
    }

    private void setBack(String key) {
        if (java.util.Objects.equals(key, back)) return;
        back = key;
        if (removeBack != null) { removeBack.run(); removeBack = null; }
        if (back != null && android.os.Build.VERSION.SDK_INT >= 33) {
            android.window.OnBackInvokedCallback callback = () -> dispatch(back, "Select", null);
            getOnBackInvokedDispatcher().registerOnBackInvokedCallback(
                android.window.OnBackInvokedDispatcher.PRIORITY_DEFAULT, callback);
            removeBack = () -> getOnBackInvokedDispatcher().unregisterOnBackInvokedCallback(callback);
        }
    }

    private void showModal(String key, int width) throws JSONException {
        if (dialog != null && !java.util.Objects.equals(key, modal)) {
            dialog.dismiss();
            dialog = null;
            modalBody = null;
        }
        modal = key;
        if (key == null) return;
        if (dialog == null) {
            dialog = new Dialog(this);
            dialog.requestWindowFeature(Window.FEATURE_NO_TITLE);
            dialog.setOnCancelListener(d -> dispatch(key, "Dismiss", null));
            dialog.setCanceledOnTouchOutside(true);
            modalBody = new ScrollView(this);
            modalBody.setBackgroundColor(surface);
            modalBody.setContentDescription(nodes.getJSONObject(key).getString("label"));
            dialog.setContentView(modalBody);
        }
        ScrollView body = modalBody;
        int w = Math.min(width - dp(32), dp(520));
        View next = bind(key, body.getChildAt(0), w);
        if (next != body.getChildAt(0)) {
            body.removeAllViews();
            body.addView(next);
        }
        if (!dialog.isShowing()) dialog.show();
        dialog.getWindow().setLayout(w, -2);
    }

    private int dp(double n) { return Math.round((float)n * getResources().getDisplayMetrics().density); }
    private GradientDrawable panel(int color, int border, int radius) {
        GradientDrawable d = new GradientDrawable();
        d.setCornerRadius(dp(radius));
        d.setColor(color);
        d.setStroke(dp(1), border);
        return d;
    }

    // Ubi packaged host begin (replace in preview)
    private void dispatch(String key, String tag, Object value) {
        if (binding || screen == 0) return;
        binding = true;
        try {
            byte[] input = key == null ? (restore == null ? null : restore.getBytes(StandardCharsets.UTF_8)) : new JSONObject().put("key", key)
                .put("tag", tag).put("value", value).toString().getBytes(StandardCharsets.UTF_8);
            JSONObject result = new JSONObject(new String(send(screen, input), StandardCharsets.UTF_8));
            if (restore != null && result.has("error")) {
                storage.edit().putString(STATE_KEY + ":rejected", restore).remove(STATE_KEY).apply();
                Toast.makeText(this, "Saved state is incompatible. Starting fresh.", Toast.LENGTH_LONG).show();
                result = new JSONObject(new String(send(screen, null), StandardCharsets.UTF_8));
            }
            restore = null;
            if (result.has("error")) throw new JSONException(result.getString("error"));
    // Ubi packaged host end
            String nextModal = result.isNull("modal") ? null : result.getString("modal");
            // Ubi packaged host begin
            if (storage != null && key != null && nextModal == null) {
                String saved = new String(send(screen, "{\"tag\":\"Save\"}".getBytes(StandardCharsets.UTF_8)), StandardCharsets.UTF_8);
                if (new JSONObject(saved).has("state")) storage.edit().putString(STATE_KEY, saved).apply();
                else Toast.makeText(this, "Could not save changes", Toast.LENGTH_LONG).show();
            }
            // Ubi packaged host end
            setBack(result.isNull("back") ? null : result.getString("back"));
            String nextRoute = result.isNull("route") ? null : result.getString("route");
            if (!java.util.Objects.equals(nextRoute, route)) scroll.scrollTo(0,0);
            route = nextRoute;
            boolean dark = result.getBoolean("dark");
            scroll.setSystemUiVisibility(dark ? 0 : View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR
                | (android.os.Build.VERSION.SDK_INT >= 26 ? View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR : 0));
            ink = dark ? 0xfff4f6fc : 0xff17233b;
            surface = dark ? 0xff21293b : 0xffffffff;
            accent = dark ? 0xffa8c8ff : 0xff2355bc;
            line = dark ? 0xff49546c : 0xffd6deec;
            scroll.setBackgroundColor(dark ? 0xff101725 : 0xfff3f6fc);
            nodes = result.getJSONObject("nodes");
            int width = dp(getResources().getConfiguration().screenWidthDp);
            showModal(nextModal, width);
            View root = bind(result.getString("root"), scroll.getChildAt(0), width);
            if (scroll.getChildAt(0) != root) {
                scroll.removeAllViews();
                scroll.addView(root);
            }
            // UBI_AFTER_EVENT
        } catch (JSONException e) {
            if (scroll.getChildCount() == 0) {
                TextView error = new TextView(this);
                error.setText(e.getMessage());
                scroll.addView(error);
            } else Toast.makeText(this, e.getMessage(), Toast.LENGTH_LONG).show();
        } finally { binding = false; }
    }

    private View bind(String key, View old, int width) throws JSONException {
        JSONObject n = nodes.getJSONObject(key);
        String kind = n.getString("kind");
        boolean groupNode = n.getJSONArray("children").length() > 0 || kind.equals("Window");
        String id = kind + ":" + groupNode + ":" + n.getBoolean("toggle") + ":"
            + (n.getBoolean("activate") || n.getBoolean("select")) + ":" + key;
        if (old != null && !id.equals(old.getTag())) old = null;
        String label = n.getString("label"), text = n.getString("text");
        if (text.isEmpty()) text = label;
        boolean enabled = !n.getBoolean("disabled");
        View view;
        if (kind.equals("Separator")) {
            view = old == null ? new View(this) : old;
            view.setMinimumHeight(dp(1));
            view.setBackgroundColor(line);
        } else if (kind.equals("Slider") || kind.equals("ProgressBar")) {
            ProgressBar bar = old != null ? (ProgressBar) old : kind.equals("Slider")
                ? new SeekBar(this) : new ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal);
            bar.setProgress(n.getInt("progress"));
            bar.setProgressTintList(ColorStateList.valueOf(accent));
            bar.setContentDescription(label);
            if (bar instanceof SeekBar) {
                bar.setMinimumHeight(dp(48));
                ((SeekBar)bar).setThumbTintList(ColorStateList.valueOf(accent));
                ((SeekBar)bar).setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener() {
                    public void onProgressChanged(SeekBar b, int v, boolean user) {
                        if (user) dispatch(key, "Select", v);
                    }
                    public void onStartTrackingTouch(SeekBar b) {}
                    public void onStopTrackingTouch(SeekBar b) {}
                });
            }
            view = bar;
        } else if (kind.endsWith("Input") || kind.equals("TextArea")) {
            EditText field = old == null ? new EditText(this) : (EditText)old;
            if (old == null) {
                field.setSingleLine(!kind.equals("TextArea"));
                if (kind.equals("PasswordInput")) field.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_PASSWORD);
                if (kind.equals("NumberInput")) field.setInputType(InputType.TYPE_CLASS_NUMBER);
                field.setPadding(dp(14),dp(10),dp(14),dp(10));
                field.addTextChangedListener(new TextWatcher() {
                    public void beforeTextChanged(CharSequence s,int start,int count,int after) {}
                    public void onTextChanged(CharSequence s,int start,int before,int count) {}
                    public void afterTextChanged(Editable s) { dispatch(key, "Input", s.toString()); }
                });
            }
            field.setHint(text);
            field.setContentDescription(label);
            field.setTextColor(ink);
            field.setHintTextColor((ink & 0xffffff) | 0x99000000);
            field.setBackground(panel(surface, line, 10));
            field.setMinHeight(dp(48));
            enabled &= !n.getBoolean("readOnly");
            String value = n.getString("value");
            if (!field.getText().toString().equals(value)) field.setText(value);
            view = field;
        } else if (kind.equals("Radio")) {
            RadioButton radio = old == null ? new RadioButton(this) : (RadioButton)old;
            radio.setText(text);
            radio.setChecked(n.getBoolean("checked"));
            radio.setTextColor(ink);
            radio.setMinHeight(dp(48));
            radio.setButtonTintList(ColorStateList.valueOf(accent));
            radio.setOnClickListener(v -> dispatch(key, "Select", null));
            view = radio;
        } else if (n.getBoolean("toggle") && n.isNull("expanded")) {
            CompoundButton button = old != null ? (CompoundButton)old :
                kind.equals("Switch") ? new Switch(this) : new CheckBox(this);
            button.setText(text);
            button.setTextColor(ink);
            button.setMinHeight(dp(48));
            ColorStateList tint = new ColorStateList(new int[][]{
                new int[]{android.R.attr.state_checked}, new int[]{}}, new int[]{accent, ink});
            if (button instanceof Switch) {
                ((Switch)button).setThumbTintList(tint);
                ((Switch)button).setTrackTintList(ColorStateList.valueOf(line));
            } else button.setButtonTintList(tint);
            button.setChecked(n.getBoolean("checked"));
            button.setOnCheckedChangeListener((v, checked) -> dispatch(key, "Toggle", checked));
            view = button;
        } else if (n.getBoolean("activate") || n.getBoolean("select") || n.getBoolean("toggle")) {
            Button button = old == null ? new Button(this) : (Button)old;
            boolean filled = n.getBoolean("select") ? n.getBoolean("checked") : n.getString("variant").equals("Primary");
            button.setText(n.isNull("expanded") ? text : (n.getBoolean("expanded") ? "−  " : "+  ") + text);
            button.setSelected(n.getBoolean("checked") || n.getBoolean("pressed"));
            button.setAllCaps(false);
            button.setMinHeight(dp(48));
            int fill = n.optString("variant").equals("Destructive") ? 0xffb42318 : 0xff2355bc;
            filled |= n.optString("variant").equals("Destructive");
            button.setTextColor(filled ? 0xffffffff : accent);
            button.setBackground(panel(filled ? fill : surface, filled ? fill : line, 10));
            button.setContentDescription(label.isEmpty() ? null : label.equals(text) ? label : label + ", " + text);
            button.setOnClickListener(v -> {
                if (n.optBoolean("toggle")) dispatch(key, "Toggle", !n.optBoolean("checked"));
                else dispatch(key, n.optBoolean("select") ? "Select" : "Activate", null);
            });
            view = button;
        } else if (groupNode) {
            LinearLayout group = old == null ? new LinearLayout(this) : (LinearLayout)old;
            boolean row = kind.equals("Row") || kind.equals("TableRow") || kind.equals("Pagination");
            group.setOrientation(row ? LinearLayout.HORIZONTAL : LinearLayout.VERTICAL);
            group.setGravity(n.getBoolean("center") ? Gravity.CENTER : row ? Gravity.CENTER_VERTICAL : Gravity.TOP);
            int pad = dp(n.getDouble("padding")), gap = dp(n.getDouble("gap"));
            group.setPadding(pad,pad,pad,pad);
            if (kind.equals("Card") || kind.equals("Overlay")) group.setBackground(panel(surface,line,18));
            JSONArray children = n.getJSONArray("children");
            int inner = Math.max(1, width - 2 * pad);
            int columns = 1;
            if (kind.equals("Grid") && getResources().getConfiguration().screenWidthDp > n.optDouble("collapse", 0)) {
                columns = Math.max(1, n.getInt("columns"));
            } else if (kind.equals("Flex")) {
                int basis = dp(112);
                for (int i = 0; i < children.length(); i++) {
                    JSONObject item = nodes.optJSONObject(children.getString(i));
                    if (item != null) basis = Math.max(basis, dp(Math.max(item.optDouble("width", 0),item.optDouble("minWidth"))));
                }
                columns = Math.max(1, Math.min(children.length(), (inner + gap) / (basis + gap)));
            }
            LinearLayout parent = group;
            int index = 0;
            for (int i = 0; i < children.length(); i++) {
                String child = children.getString(i);
                if (!nodes.has(child) || child.equals(modal)) continue;
                int slot = columns > 1 ? index % columns : index;
                if (columns > 1 && slot == 0) {
                    int r = index / columns;
                    View existing = group.getChildAt(r);
                    if (existing == null || !"grid-row".equals(existing.getTag())) {
                        if (existing != null) group.removeViewAt(r);
                        parent = new LinearLayout(this);
                        parent.setTag("grid-row");
                        group.addView(parent, r);
                    } else parent = (LinearLayout)existing;
                    LinearLayout.LayoutParams strip = new LinearLayout.LayoutParams(-1,-2);
                    if (r > 0) strip.topMargin = gap;
                    parent.setLayoutParams(strip);
                }
                View previous = parent.getChildAt(slot);
                int lanes = row ? Math.max(1, children.length()) : columns;
                int cell = Math.max(1, (inner - gap * (lanes - 1)) / lanes);
                JSONObject spec = nodes.getJSONObject(child);
                int preferred = spec.isNull("percent") ? dp(spec.optDouble("width",0))
                    : (int)(inner * spec.getDouble("percent"));
                if (!spec.isNull("maxWidth")) preferred = Math.min(preferred > 0 ? preferred : cell, dp(spec.getDouble("maxWidth")));
                int actual = preferred > 0 ? Math.min(preferred, row ? inner : cell) : cell;
                View next = bind(child, previous, actual);
                if (previous != next) {
                    if (previous != null) parent.removeViewAt(slot);
                    parent.addView(next, slot);
                }
                // A plain View fills the space it is offered, so a separator needs its height.
                int height = next instanceof SeekBar ? dp(48) : spec.getString("kind").equals("Separator") ? dp(1) : -2;
                float weight = row && preferred == 0 ? Math.max(1, (float)spec.getDouble("grow")) : 0;
                LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(weight > 0 ? 0 : actual, height, weight);
                if (slot > 0) { if (row || columns > 1) params.setMarginStart(gap); else params.topMargin = gap; }
                next.setLayoutParams(params);
                index++;
                if (columns > 1 && slot + 1 == columns) trim(parent, columns);
            }
            if (columns > 1 && index % columns != 0) trim(parent, index % columns);
            trim(group, (index + columns - 1) / columns);
            view = group;
        } else {
            TextView title = old == null ? new TextView(this) : (TextView)old;
            title.setText(text);
            boolean heading = kind.equals("Heading");
            title.setTextSize(heading ? Math.max(20, n.getInt("size")) : n.getInt("size"));
            title.setTypeface(Typeface.DEFAULT, heading ? Typeface.BOLD : Typeface.NORMAL);
            if (android.os.Build.VERSION.SDK_INT >= 28) title.setAccessibilityHeading(heading);
            int color = kind.equals("Badge") || kind.equals("Link") ? accent : ink;
            switch (n.getString("tone")) {
                case "Danger": color = surface == 0xffffffff ? 0xffb42318 : 0xffffb4ac; break;
                case "Success": color = surface == 0xffffffff ? 0xff12643e : 0xff83ebba; break;
                case "Warning": color = surface == 0xffffffff ? 0xff844600 : 0xffffce80; break;
            }
            title.setTextColor(color);
            if (kind.equals("Badge")) {
                title.setBackground(panel(surface, color, 14));
                title.setPadding(dp(10),dp(5),dp(10),dp(5));
                title.setGravity(Gravity.CENTER);
            }
            view = title;
        }
        view.setTag(id);
        view.setEnabled(enabled);
        view.setAlpha((float)n.getDouble("opacity") * (enabled ? 1f : 0.5f));
        return view;
    }

    private static void trim(LinearLayout group, int count) {
        if (group.getChildCount() > count) group.removeViews(count, group.getChildCount() - count);
    }
}
