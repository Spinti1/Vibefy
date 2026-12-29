package online.usevibefy.mobile;

import java.nio.ByteBuffer;

/** Five peaking filters per channel. Configurations are immutable once published. */
final class PlaybackEq {
    private static final int[] HZ = {60,230,910,3600,14000};
    static volatile int[] settings;
    private Bank current, previous;
    private int rate, channels, remaining, ramp;

    void reset() {
        current = previous = null;
        remaining = 0;
    }

    void process(ByteBuffer pcm, int hz, int count) {
        int[] gains = settings;
        if (hz <= 0 || count <= 0) return;
        if (rate != hz || channels != count) {
            reset();
            rate = hz;
            channels = count;
            ramp = Math.max(1, hz / 80);
        }
        if (remaining == 0 && gains != (current == null ? null : current.gains)) {
            previous = current;
            current = gains == null ? null : new Bank(gains, hz, count);
            remaining = ramp;
        }
        if (current == null && previous == null) return;
        for (int i = pcm.position(); i + 2 * count <= pcm.limit(); i += 2 * count) {
            double weight = (double) remaining / ramp;
            for (int c = 0; c < count; c++) {
                int offset = i + 2 * c;
                double x = pcm.getShort(offset);
                double y = current == null ? x : current.filter(x,c);
                if (remaining > 0) y += weight * ((previous == null ? x : previous.filter(x,c)) - y);
                pcm.putShort(offset, (short) Math.max(-32768, Math.min(32767, Math.round(y))));
            }
            if (remaining > 0 && --remaining == 0) previous = null;
        }
    }

    private static final class Bank {
        final int[] gains;
        final double[][] coefficients = new double[5][5];
        final double[][] memory;

        Bank(int[] gains, int rate, int channels) {
            this.gains = gains;
            memory = new double[channels][10];
            for (int i = 0; i < HZ.length; i++) {
                if (gains[i] == 0 || 2 * HZ[i] >= rate) continue;
                double a = Math.pow(10, gains[i] / 40.0);
                double w = 2 * Math.PI * HZ[i] / rate, alpha = Math.sin(w) / 2;
                double scale = 1 / (1 + alpha / a);
                double[] k = coefficients[i];
                k[0] = (1 + alpha * a) * scale;
                k[1] = -2 * Math.cos(w) * scale;
                k[2] = (1 - alpha * a) * scale;
                k[3] = k[1];
                k[4] = (1 - alpha / a) * scale;
            }
        }

        double filter(double x, int channel) {
            double[] z = memory[channel];
            for (int i = 0; i < coefficients.length; i++) {
                double[] k = coefficients[i];
                if (k[0] == 0) continue;
                int j = i * 2;
                double y = x * k[0] + z[j];
                z[j] = k[1] * x - k[3] * y + z[j+1];
                z[j+1] = k[2] * x - k[4] * y;
                x = y;
            }
            return x;
        }
    }
}
