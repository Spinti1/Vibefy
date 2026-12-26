package online.usevibefy.mobile;

import static org.junit.Assert.*;
import androidx.media3.common.C;
import androidx.media3.common.audio.AudioProcessor;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import org.junit.Test;

public class PlaybackLevelTest {
    private static PlaybackLevel level() throws Exception {
        PlaybackLevel level = new PlaybackLevel();
        level.configure(new AudioProcessor.AudioFormat(8000, 1, C.ENCODING_PCM_16BIT));
        level.flush();
        return level;
    }

    private static short second(PlaybackLevel level, short sample) {
        ByteBuffer data = ByteBuffer.allocateDirect(16000).order(ByteOrder.nativeOrder());
        while (data.hasRemaining()) data.putShort(sample);
        data.flip();
        level.queueInput(data);
        ByteBuffer output = level.getOutput();
        assertEquals(16000, output.remaining());
        return output.getShort(15998);
    }

    @Test public void disabledIsTransparentAndEnabledBalancesLoudMusic() throws Exception {
        PlaybackLevel level = level();
        assertEquals(24000, second(level,(short)24000));
        level.enabled = true;
        assertTrue(second(level,(short)24000) < 15000);
    }

    @Test public void calibratedGainDoesNotPumpOrJumpAtHandoff() throws Exception {
        PlaybackLevel preview = level();
        preview.enabled = true;
        for(int i=0;i<24;i++) second(preview,(short)16000);
        short quiet = second(preview,(short)4000);
        short loud = second(preview,(short)24000);
        assertEquals(quiet * 6, loud, 5);
        PlaybackLevel main = level();
        main.enabled = true;
        main.continueFrom(preview);
        main.flush();
        assertEquals(loud,second(main,(short)24000),1);
        assertEquals(quiet,second(main,(short)4000),1);
    }

    @Test public void silenceResetsOnSignalOrSeek() throws Exception {
        PlaybackLevel level = level();
        for(int i=0;i<29;i++) second(level,(short)0);
        assertFalse(level.silent);
        second(level,(short)0);
        assertTrue(level.silent);
        second(level,(short)1);
        assertFalse(level.silent);
        level.flush();
        assertFalse(level.silent);
    }
    @Test public void spectrumTracksToneWithoutChangingSamples() throws Exception {
        PlaybackLevel level=level();
        PlaybackLevel.visual=true;
        try {
            ByteBuffer data=ByteBuffer.allocateDirect(16000).order(ByteOrder.nativeOrder());
            for(int i=0;i<8000;i++)data.putShort((short)(8000*Math.sin(2*Math.PI*520*i/8000)));
            data.flip();
            ByteBuffer expected=data.asReadOnlyBuffer();
            level.queueInput(data);
            assertEquals(expected,level.getOutput());
            int[] bins=PlaybackLevel.spectrum;
            assertEquals(24,bins.length);
            assertTrue(bins[10]>bins[3] && bins[10]>bins[15]);
            level.flush();
            assertNull(PlaybackLevel.spectrum);
        } finally {PlaybackLevel.visual=false;}
    }
}
