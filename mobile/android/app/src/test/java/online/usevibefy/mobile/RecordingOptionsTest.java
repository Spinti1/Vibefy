package online.usevibefy.mobile;
import static org.junit.Assert.*;
import org.junit.Test;
import java.util.List;

public class RecordingOptionsTest {
 @Test public void choosesEachAlternativeOnce(){
  String a="aaaaaaaaaaa",b="bbbbbbbbbbb",c="ccccccccccc";
  List<String> options=List.of(b,c);
  assertEquals(b,NativeMediaPolicy.nextRecording(a,a,options));
  assertEquals(c,NativeMediaPolicy.nextRecording(a,b,options));
  assertNull(NativeMediaPolicy.nextRecording(a,c,options));
  assertNull(NativeMediaPolicy.nextRecording(a,a,List.of(a,"http://example.org")));
  assertNull(NativeMediaPolicy.nextRecording(a,"ddddddddddd",options));
 }
}
