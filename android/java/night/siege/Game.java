package night.siege;

import android.app.NativeActivity;
import android.content.Context;
import android.net.wifi.WifiManager;
import android.os.Build;
import android.os.Bundle;
import android.os.Process;
import android.system.ErrnoException;
import android.system.Os;
import android.view.View;
import android.view.WindowManager;

/** Готовит то, чего игра ждёт от Windows: папку для сохранений и имя игрока. Сама игра лежит в libnight_siege.so. */
public class Game extends NativeActivity {
    /** Пока на замок есть ссылка, он держится: брошенный снимает сборщик мусора, и лобби пропадают. */
    private WifiManager.MulticastLock lock;

    @Override
    protected void onCreate(Bundle state) {
        // Переменные нужны раньше, чем запустится игра.
        try {
            Os.setenv("APPDATA", getFilesDir().getPath(), true);
            Os.setenv("USERNAME", Build.MODEL, true);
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
