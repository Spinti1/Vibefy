package online.usevibefy.mobile;

import androidx.media3.common.C;
import androidx.media3.common.audio.BaseAudioProcessor;
import java.nio.ByteBuffer;

/** PCM only. No microphone, capture permission, second decoder or change to device volume. */
@androidx.media3.common.util.UnstableApi
final class PlaybackLevel extends BaseAudioProcessor {
    // Read-only spectrum. Keep the existing PCM path and avoid microphone access.
    static volatile boolean visual;
    static volatile int[] spectrum;
    private final float[] wave = new float[1024];
    private int cursor, frames;
    private void analyse(ByteBuffer pcm) {
        int rate=inputAudioFormat.sampleRate;
        int stride=2*inputAudioFormat.channelCount;
        if(rate<=0 || stride<=0)return;
        for(int i=pcm.position();i+stride<=pcm.limit();i+=stride){
            wave[cursor]=pcm.getShort(i)/32768f;
            cursor=(cursor+1)&1023;
            if(++frames<rate/25)continue;
            frames=0;
            int[] bins=new int[24];
            for(int k=0;k<bins.length;k++){
                double hz=55*Math.pow(180,k/23.0);
                if(hz>=rate*0.49)break;
                double coeff=2*Math.cos(2*Math.PI*hz/rate),a=0,b=0;
                for(int n=0;n<1024;n++){
                    double value=wave[(cursor+n)&1023]*(1-Math.abs(n-512)/512.0)+coeff*a-b;
                    b=a;a=value;
                }
                double magnitude=Math.sqrt(Math.max(0,a*a+b*b-coeff*a*b))/256;
                bins[k]=(int)Math.min(255,45*Math.log1p(380*magnitude));
            }
            spectrum=bins;
        }
    }
    volatile boolean enabled;
    volatile boolean silent;
    private double gain = 1, power;
    private long zeros;

    @Override protected AudioFormat onConfigure(AudioFormat input) {
        return input.encoding == C.ENCODING_PCM_16BIT ? input : AudioFormat.NOT_SET;
    }

    @Override protected void onFlush() {
        cursor=frames=0; spectrum=null; java.util.Arrays.fill(wave,0);
        gain = 1;
        power = zeros = 0;
        silent = false;
    }

    @Override public void queueInput(ByteBuffer input) {
        int bytes = input.remaining(), count = bytes / 2;
        if (count == 0) return;
        if(visual)analyse(input);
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
