package online.usevibefy.mobile;

import java.nio.ByteBuffer;
import org.junit.Test;
import static org.junit.Assert.*;

public class PlaybackEqTest {
 @Test public void boostIsChannelLocalAndBypassRestoresPcm(){
  PlaybackEq eq=new PlaybackEq();
  ByteBuffer pcm=ByteBuffer.allocate(4800*4);
  for(int i=0;i<4800;i++)pcm.putShort(i*4,(short)(2000*Math.sin(2*Math.PI*910*i/48000)));
  byte[] original=pcm.array().clone();
  try{
   PlaybackEq.settings=new int[]{0,0,6,0,0};
   eq.process(pcm,48000,2);
   int peak=0;
   for(int i=2400;i<4800;i++){
    peak=Math.max(peak,Math.abs(pcm.getShort(i*4)));
    assertEquals(0,pcm.getShort(i*4+2));
   }
   assertTrue(peak>3900 && peak<4100);
   PlaybackEq.settings=null;
   eq.process(pcm,48000,2);
   pcm.put(original).flip();
   eq.process(pcm,48000,2);
   assertArrayEquals(original,pcm.array());
  }finally{PlaybackEq.settings=null;}
 }
}
