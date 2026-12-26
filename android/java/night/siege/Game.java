package night.siege;

import android.app.NativeActivity;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.ContentValues;
import android.content.Context;
import android.net.Uri;
import android.net.wifi.WifiManager;
import android.os.Build;
import android.os.Bundle;
import android.os.Environment;
import android.os.FileObserver;
import android.os.Process;
import android.provider.MediaStore;
import android.system.ErrnoException;
import android.system.Os;
import android.util.Log;
import android.view.DisplayCutout;
import android.view.KeyCharacterMap;
import android.view.KeyEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowManager;
import android.view.inputmethod.BaseInputConnection;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import java.io.File;
import java.io.IOException;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;

/** Готовит то, чего игра ждёт от Windows: папку для сохранений и имя игрока. Сама игра лежит в libnight_siege.so. */
public class Game extends NativeActivity {
    /** Пока на замок есть ссылка, он держится: брошенный снимает сборщик мусора, и лобби пропадают. */
    private WifiManager.MulticastLock lock;
    /** Игра не видит буфер обмена и просит о нём файлами. */
    private FileObserver post;
    /** Номер следующего набранного куска текста. */
    private int typed;

    @Override
    protected void onCreate(Bundle state) {
        // Переменные нужны раньше, чем запустится игра.
        try {
            Os.setenv("APPDATA", getFilesDir().getPath(), true);
            Os.setenv("USERNAME", Build.MODEL, true);
            // Осторожное рисование (src/main.rs): у Mali драйвер падает, когда шейдеры собирают два потока сразу.
            // Проверено без него только на Snapdragon. После вылета осторожно и там.
            boolean known = Build.SOC_MANUFACTURER.equals("QTI") || Build.SOC_MANUFACTURER.equalsIgnoreCase("Qualcomm");
            if (!known || Start.memory(this).getBoolean("plain", false)) {
                Os.setenv("NIGHT_SIEGE_PLAIN", "1", true);
            }
        } catch (ErrnoException e) {
            throw new IllegalStateException(e);
        }
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        // Без этого телефон не слышит объявлений лобби по Wi-Fi.
        WifiManager wifi = (WifiManager) getApplicationContext().getSystemService(Context.WIFI_SERVICE);
        if (wifi != null) {
            lock = wifi.createMulticastLock("night-siege");
            lock.acquire();
        }
        super.onCreate(state);
        // NativeActivity затирает режим из манифеста, и клавиатура открывается сразу: Keys для системы — поле ввода в фокусе.
        getWindow().setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_STATE_ALWAYS_HIDDEN | WindowManager.LayoutParams.SOFT_INPUT_ADJUST_NOTHING);
        // Вырез камеры: где он сейчас, меняется с поворотом телефона.
        getWindow().getDecorView().setOnApplyWindowInsetsListener((v, i) -> {
            DisplayCutout c = i.getDisplayCutout();
            tell("insets.txt", c == null ? "0 0 0 0" : c.getSafeInsetLeft() + " " + c.getSafeInsetTop() + " " + c.getSafeInsetRight() + " " + c.getSafeInsetBottom());
            return v.onApplyWindowInsets(i);
        });
        post = new FileObserver(getFilesDir(), FileObserver.MOVED_TO) {
            @Override
            public void onEvent(int event, String name) {
                if ("copy.ask".equals(name) || "paste.ask".equals(name)) {
                    runOnUiThread(() -> clip(name));
                } else if ("share.ask".equals(name)) {
                    share();
                }
            }
        };
        post.startWatching();
        Keys keys = new Keys(this);
        addContentView(keys, new ViewGroup.LayoutParams(1, 1));
        keys.requestFocus();
    }

    /** Положить в буфер обмена то, что написала игра, или рассказать ей, что там лежит. */
    private void clip(String name) {
        ClipboardManager board = getSystemService(ClipboardManager.class);
        File ask = new File(getFilesDir(), name);
        try {
            if (name.startsWith("copy")) {
                board.setPrimaryClip(ClipData.newPlainText("Night Siege", new String(Files.readAllBytes(ask.toPath()), StandardCharsets.UTF_8)));
            } else {
                ClipData all = board.getPrimaryClip();
                CharSequence text = all == null || all.getItemCount() == 0 ? null : all.getItemAt(0).coerceToText(this);
                if (text != null) {
                    tell("clip.txt", text.length() > 400 ? text.toString().substring(0, 400) : text.toString());
                }
            }
        } catch (IOException e) {
            Log.w("night-siege", name, e);
        }
        ask.delete();
    }

    /** Скопировать отчёт об ошибке в «Загрузки»: папку игры на телефоне открыть нечем. Рядом с текстом лежит снимок. */
    private void share() {
        File ask = new File(getFilesDir(), "share.ask");
        try {
            File text = new File(new String(Files.readAllBytes(ask.toPath()), StandardCharsets.UTF_8));
            File shot = new File(text.getPath().replaceAll("txt$", "jpg"));
            for (File f : new File[] {text, shot}) {
                if (!f.exists()) {
                    continue;
                }
                ContentValues v = new ContentValues();
                v.put(MediaStore.MediaColumns.DISPLAY_NAME, f.getName());
                v.put(MediaStore.MediaColumns.MIME_TYPE, f == text ? "text/plain" : "image/jpeg");
                v.put(MediaStore.MediaColumns.RELATIVE_PATH, Environment.DIRECTORY_DOWNLOADS + "/Night Siege");
                Uri to = getContentResolver().insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, v);
                if (to == null) {
                    throw new IOException("нет места для " + f.getName());
                }
                try (OutputStream out = getContentResolver().openOutputStream(to)) {
                    Files.copy(f.toPath(), out);
                }
            }
        } catch (IOException | RuntimeException e) {
            Log.w("night-siege", "share", e);
        }
        ask.delete();
    }

    /** Файл появляется целиком: игра читает его из своего потока. */
    private void tell(String name, String text) {
        File to = new File(getFilesDir(), name), draft = new File(getFilesDir(), name + ".tmp");
        try {
            Files.write(draft.toPath(), text.getBytes(StandardCharsets.UTF_8));
            Os.rename(draft.getPath(), to.getPath());
        } catch (IOException | ErrnoException e) {
            Log.w("night-siege", name, e);
        }
    }

    /**
     * Адресат экранной клавиатуры. Игра рисует поля сама, и системе не видно, что в них печатают: без этой точки
     * клавиатура не откроется. Набранное уходит в игру нажатиями клавиш, а буквы, которых нет на английской раскладке, — файлами typed-N.txt.
     */
    private final class Keys extends View {
        Keys(Context c) {
            super(c);
            setFocusable(true);
            setFocusableInTouchMode(true);
            setDefaultFocusHighlightEnabled(false);
        }

        @Override
        public boolean onCheckIsTextEditor() {
            return true;
        }

        /** Клавиатуру просят для всего окна, а печатают сюда. */
        @Override
        public boolean checkInputConnectionProxy(View v) {
            return true;
        }

        @Override
        public InputConnection onCreateInputConnection(EditorInfo i) {
            i.inputType = EditorInfo.TYPE_NULL;
            // Поле должно остаться на виду, а не смениться полноэкранной строкой системы.
            i.imeOptions = EditorInfo.IME_FLAG_NO_FULLSCREEN | EditorInfo.IME_FLAG_NO_EXTRACT_UI | EditorInfo.IME_ACTION_DONE;
            return new BaseInputConnection(this, false) {
                @Override
                public boolean commitText(CharSequence text, int cursor) {
                    KeyEvent[] all = KeyCharacterMap.load(KeyCharacterMap.VIRTUAL_KEYBOARD).getEvents(text.toString().toCharArray());
                    if (all == null) {
                        tell("typed-" + typed++ + ".txt", text.toString());
                        return true;
                    }
                    for (KeyEvent e : all) {
                        sendKeyEvent(e);
                    }
                    return true;
                }

                @Override
                public boolean deleteSurroundingText(int before, int after) {
                    for (int k = 0; k < before; k++) {
                        sendKeyEvent(new KeyEvent(KeyEvent.ACTION_DOWN, KeyEvent.KEYCODE_DEL));
                        sendKeyEvent(new KeyEvent(KeyEvent.ACTION_UP, KeyEvent.KEYCODE_DEL));
                    }
                    return true;
                }
            };
        }
    }

    /** Полосы системы убраны, чтобы жест «Назад» не срабатывал от рычага у края. */
    @Override
    public void onWindowFocusChanged(boolean focus) {
        super.onWindowFocusChanged(focus);
        if (focus) {
            getWindow().getDecorView().setSystemUiVisibility(View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION | View.SYSTEM_UI_FLAG_FULLSCREEN | View.SYSTEM_UI_FLAG_LAYOUT_STABLE | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN);
        }
    }

    /** Второй раз в том же процессе игра не запустится: закрытая должна исчезнуть целиком. */
    @Override
    protected void onDestroy() {
        Process.killProcess(Process.myPid());
    }
}
