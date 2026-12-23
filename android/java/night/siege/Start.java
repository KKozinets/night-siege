package night.siege;

import android.app.Activity;
import android.app.ActivityManager;
import android.app.AlertDialog;
import android.app.ApplicationExitInfo;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.os.Build;
import android.os.Bundle;
import android.util.Log;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.ArrayDeque;
import java.util.List;

/**
 * Первое, что открывает значок. Если прошлый запуск кончился вылетом, показывает его причину обычным окном системы:
 * движок и видеокарта ещё не тронуты, поэтому окно видно, даже когда сама игра не запускается.
 */
public class Start extends Activity {
    /** Время вылета, о котором рассказано. */
    private long told;

    static SharedPreferences memory(Context c) {
        return c.getSharedPreferences("starts", MODE_PRIVATE);
    }

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        String text = fallen();
        if (text == null) {
            play();
            return;
        }
        AlertDialog d = new AlertDialog.Builder(this, android.R.style.Theme_DeviceDefault_Dialog_Alert)
            .setTitle("В прошлый раз игра закрылась сама")
            .setMessage("Пришлите этот текст автору, по нему видно причину. Сейчас игра запустится с самой простой графикой.\n\n" + text)
            .setPositiveButton("Играть", (w, k) -> {
                memory(this).edit().putLong("told", told).commit();
                play();
            })
            .setNegativeButton("Копировать", null)
            .setNeutralButton("Поделиться", null)
            .setCancelable(false)
            .show();
        // Эти две кнопки окно не закрывают.
        d.getButton(AlertDialog.BUTTON_NEGATIVE).setOnClickListener(v -> getSystemService(ClipboardManager.class).setPrimaryClip(ClipData.newPlainText("Night Siege", text)));
        d.getButton(AlertDialog.BUTTON_NEUTRAL).setOnClickListener(v -> startActivity(Intent.createChooser(new Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, text), null)));
    }

    private void play() {
        startActivity(new Intent(this, Game.class));
        finish();
    }

    private static byte[] all(InputStream in) throws IOException {
        ByteArrayOutputStream o = new ByteArrayOutputStream();
        byte[] part = new byte[65536];
        for (int n; (n = in.read(part)) > 0; ) {
            o.write(part, 0, n);
        }
        return o.toByteArray();
    }

    /** Рассказ о прошлом вылете, null — его не было или о нём уже сказали. Читать до запуска игры: она начинает журнал заново. */
    private String fallen() {
        try {
            List<ApplicationExitInfo> all = getSystemService(ActivityManager.class).getHistoricalProcessExitReasons(null, 0, 1);
            if (all.isEmpty() || all.get(0).getTimestamp() <= memory(this).getLong("told", 0)) {
                return null;
            }
            ApplicationExitInfo last = all.get(0);
            File home = new File(getFilesDir(), "Night Siege"), crash = new File(home, "crash.txt"), log = new File(home, "game.log"), mark = new File(home, "running.txt");
            ArrayDeque<String> lines = new ArrayDeque<>();
            String gpu = "";
            boolean quit = false;
            if (log.exists()) {
                for (String l : Files.readAllLines(log.toPath())) {
                    if (l.contains("AdapterInfo {")) {
                        gpu = l.substring(l.indexOf("AdapterInfo {"));
                    } else if (l.contains(" WARN ") || l.contains(" ERROR ")) {
                        lines.add(l.length() > 300 ? l.substring(0, 300) : l);
                        if (lines.size() > 8) {
                            lines.remove();
                        }
                    }
                    quit |= l.contains("Quitting the application due to");
                }
            }
            String why;
            switch (last.getReason()) {
                case ApplicationExitInfo.REASON_CRASH_NATIVE: why = "ошибка в игре или драйвере"; break;
                case ApplicationExitInfo.REASON_CRASH: why = "ошибка в Java"; break;
                case ApplicationExitInfo.REASON_ANR: why = "игра не отвечала"; break;
                // Свёрнутую игру система закрывает ради памяти сама, это не вылет.
                case ApplicationExitInfo.REASON_LOW_MEMORY: why = mark.exists() ? "не хватило памяти" : null; break;
                case ApplicationExitInfo.REASON_INITIALIZATION_FAILURE: why = "не запустилась"; break;
                default: why = quit ? "отказала видеокарта" : crash.exists() ? "ошибка в игре" : null;
            }
            if (why == null) {
                return null;
            }
            if (quit || crash.exists() || last.getReason() == ApplicationExitInfo.REASON_CRASH_NATIVE) {
                memory(this).edit().putBoolean("plain", true).commit();
            }
            // По этой отметке игра сама ставит самые лёгкие настройки (src/canvas.rs).
            home.mkdirs();
            mark.createNewFile();
            StringBuilder s = new StringBuilder(why).append(", код ").append(last.getReason()).append('/').append(last.getStatus()).append('\n');
            s.append(Build.MANUFACTURER).append(' ').append(Build.MODEL).append(", ").append(Build.SOC_MANUFACTURER).append(' ').append(Build.SOC_MODEL);
            s.append("\nAndroid ").append(Build.VERSION.RELEASE).append(", ").append(Build.DISPLAY).append('\n').append(gpu).append('\n');
            if (last.getDescription() != null) {
                s.append(last.getDescription()).append('\n');
            }
            if (last.getReason() == ApplicationExitInfo.REASON_CRASH_NATIVE) {
                // Со стеком или без, остальное всё равно пригодится.
                try (InputStream in = last.getTraceInputStream()) {
                    s.append(in == null ? "без стека" : Fall.read(all(in))).append('\n');
                } catch (IOException | RuntimeException e) {
                    s.append("стек не прочитан: ").append(e).append('\n');
                }
            }
            if (crash.exists()) {
                s.append(new String(Files.readAllBytes(crash.toPath()), StandardCharsets.UTF_8)).append('\n');
            }
            lines.forEach(l -> s.append(l).append('\n'));
            told = last.getTimestamp();
            return s.toString().trim();
        } catch (IOException | RuntimeException e) {
            Log.w("night-siege", "прошлый вылет", e);
            return null;
        }
    }
}
