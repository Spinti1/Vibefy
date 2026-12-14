package online.usevibefy.mobile;

import androidx.media3.common.C;
import androidx.media3.common.audio.BaseAudioProcessor;
import java.nio.ByteBuffer;

/** PCM only. No microphone, capture permission, second decoder or change to device volume. */
@androidx.media3.common.util.UnstableApi
final class PlaybackLevel extends BaseAudioProcessor {
    volatile boolean enabled;
    volatile boolean silent;
    private double gain = 1, power;
    private long zeros;

    @Override protected AudioFormat onConfigure(AudioFormat input) {
        return input.encoding == C.ENCODING_PCM_16BIT ? input : AudioFormat.NOT_SET;
    }

    @Override protected void onFlush() {
        gain = 1;
        power = zeros = 0;
        silent = false;
    }

    @Override public void queueInput(ByteBuffer input) {
        int bytes = input.remaining(), count = bytes / 2;
        if (count == 0) return;
        ByteBuffer output = replaceOutputBuffer(bytes);
        boolean normalize = enabled;
        long energy = 0;
        for (int i = input.position(); i + 1 < input.limit(); i += 2) {
            int sample = input.getShort(i);
            energy += sample * sample;
            if (!normalize && energy > 0) break;
        }
        long rate = (long) inputAudioFormat.sampleRate * inputAudioFormat.channelCount;
        zeros = energy == 0 ? zeros + count : 0;
        silent = zeros >= 30 * rate;
        if (!normalize) {
            gain = 1;
            power = 0;
            output.put(input);
        } else {
            double block = energy / (1073741824.0 * count);
            double seconds = (double) count / rate;
            if (block > 0.0001) {
                double weight = 1 - Math.exp(-seconds / (block > power ? 0.6 : 6));
                power = power == 0 ? block : power + (block - power) * weight;
            }
            double target = power == 0 ? 1 : Math.max(0.35, Math.min(1.41, 0.13 / Math.sqrt(power)));
            double step = (target - gain) * (1 - Math.exp(-seconds / 0.5)) / count;
            while (input.remaining() >= 2) {
                gain += step;
                int value = (int) Math.round(input.getShort() * gain);
                output.putShort((short) Math.max(-32768, Math.min(32767, value)));
            }
        }
        output.flip();
    }
}
