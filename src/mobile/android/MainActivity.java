package dev.ubi.app;

import android.app.Activity;
import android.os.Bundle;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import java.nio.charset.StandardCharsets;

public final class MainActivity extends Activity {
    static { System.loadLibrary("ubi"); }
    private static native byte[] runUbi();
    private TextView status, output;
    private Button run;

    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        LinearLayout screen = new LinearLayout(this);
        screen.setOrientation(LinearLayout.VERTICAL);
        int pad = Math.round(24 * getResources().getDisplayMetrics().density);
        screen.setOnApplyWindowInsetsListener((view, insets) -> {
            view.setPadding(pad + insets.getSystemWindowInsetLeft(), pad + insets.getSystemWindowInsetTop(),
                pad + insets.getSystemWindowInsetRight(), pad + insets.getSystemWindowInsetBottom());
            return insets;
        });
        status = new TextView(this);
        status.setTextSize(16);
        status.setAccessibilityLiveRegion(TextView.ACCESSIBILITY_LIVE_REGION_POLITE);
        screen.addView(status);
        output = new TextView(this);
        output.setTextSize(24);
        output.setTextIsSelectable(true);
        output.setPadding(0, pad, 0, pad);
        ScrollView scroll = new ScrollView(this);
        scroll.addView(output);
        screen.addView(scroll, new LinearLayout.LayoutParams(-1, 0, 1));
        run = new Button(this);
        run.setText("Run again");
        run.setOnClickListener(v -> execute());
        screen.addView(run);
        setContentView(screen);
        execute();
    }

    private void execute() {
        run.setEnabled(false);
        status.setText("Running…");
        new Thread(() -> {
            byte[] result = runUbi();
            String text = result == null ? "Output exceeds 4 MiB" :
                new String(result, 1, result.length - 1, StandardCharsets.UTF_8);
            runOnUiThread(() -> {
                if (isFinishing() || isDestroyed()) return;
                status.setText(result != null && result[0] == 0 ? "Result" : "Runtime error");
                output.setText(text);
                run.setEnabled(true);
            });
        }, "ubi-main").start();
    }
}
