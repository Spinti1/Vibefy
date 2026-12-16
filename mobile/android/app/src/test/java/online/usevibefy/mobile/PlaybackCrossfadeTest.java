package online.usevibefy.mobile;
import org.junit.Test;
import static org.junit.Assert.assertEquals;
public class PlaybackCrossfadeTest {
    @Test public void curveIsBoundedAndContinuous() {
        assertEquals(0f, PlaybackCrossfade.gain(9000, 4000), .001);
        assertEquals(.5f, PlaybackCrossfade.gain(2000, 4000), .001);
        assertEquals(1f, PlaybackCrossfade.gain(-1, 4000), .001);
        assertEquals(0f, PlaybackCrossfade.gain(0, 0), .001);
    }
}
