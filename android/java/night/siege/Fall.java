package night.siege;

import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;

/** Запись системы о вылете (tombstone.proto): сигнал, сообщение и стек упавшего потока. Нужны единицы полей, поэтому разбор свой. */
final class Fall {
    private static final int FRAMES = 14;
    private String signal = "", abort = "", stack = "";

    /** Описание в несколько строк. На непонятной записи бросает исключение. */
    static String read(byte[] all) {
        Fall f = new Fall();
        long[] tid = {-1};
        // Номер упавшего потока стоит раньше самих потоков, но порядок полей не обещан: два прохода.
        each(all, (k, n, b) -> {
            if (k == 6) tid[0] = n;
            if (k == 10) f.signal = pick(b, 2) + " " + pick(b, 4);
            if (k == 14) f.abort = text(b);
        });
        each(all, (k, n, b) -> {
            if (k != 16) return;
            long[] id = {-1};
            each(b, (k2, n2, b2) -> {
                if (k2 == 1) id[0] = n2;
                if (k2 == 2 && id[0] == tid[0]) f.stack = thread(b2);
            });
        });
        return (f.signal + "\n" + (f.abort.isEmpty() ? "" : f.abort + "\n") + f.stack).trim();
    }

    private static String thread(byte[] t) {
        StringBuilder s = new StringBuilder("поток " + pick(t, 2) + "\n");
        int[] left = {FRAMES};
        each(t, (k, n, b) -> {
            if (k != 4 || left[0]-- <= 0) return;
            long[] pc = {0};
            each(b, (k2, n2, b2) -> {
                if (k2 == 1) pc[0] = n2;
            });
            String file = pick(b, 6), name = pick(b, 4);
            s.append(file.substring(file.lastIndexOf('/') + 1)).append(" +").append(Long.toHexString(pc[0]));
            if (!name.isEmpty()) s.append(' ').append(name, 0, Math.min(name.length(), 90));
            s.append('\n');
        });
        return s.toString();
    }

    private interface Field {
        /** Число, если поле числовое, иначе байты. */
        void got(int key, long number, byte[] bytes);
    }

    private static final byte[] NONE = {};

    private static void each(byte[] all, Field f) {
        ByteBuffer b = ByteBuffer.wrap(all).order(ByteOrder.LITTLE_ENDIAN);
        while (b.hasRemaining()) {
            long tag = number(b);
            int key = (int) (tag >>> 3);
            switch ((int) (tag & 7)) {
                case 0 -> f.got(key, number(b), NONE);
                case 1 -> f.got(key, b.getLong(), NONE);
                case 5 -> f.got(key, b.getInt(), NONE);
                case 2 -> {
                    byte[] part = new byte[Math.toIntExact(number(b))];
                    b.get(part);
                    f.got(key, 0, part);
                }
                default -> throw new IllegalArgumentException("поле " + tag);
            }
        }
    }

    private static long number(ByteBuffer b) {
        long n = 0;
        for (int k = 0; k < 64; k += 7) {
            byte c = b.get();
            n |= (long) (c & 127) << k;
            if (c >= 0) return n;
        }
        throw new IllegalArgumentException("длинное число");
    }

    private static String pick(byte[] all, int key) {
        String[] s = {""};
        each(all, (k, n, b) -> {
            if (k == key) s[0] = text(b);
        });
        return s[0];
    }

    private static String text(byte[] b) {
        return new String(b, StandardCharsets.UTF_8);
    }
}
